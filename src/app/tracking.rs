use super::{App, Message, ViewMode};
use crate::model::WindowState;
use crate::model::{Screen, WindowInfo, WindowPlacement, WindowTarget};
use crate::win32;
use iced::Task;

const DESKTOP_QUEUE: usize = 16;

#[derive(Default)]
struct DesktopSnapshot {
    screens: Vec<Screen>,
    placements: Vec<(WindowTarget, Option<WindowPlacement>)>,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum DesktopChange {
    None,
    ScreensChanged {
        moved: Vec<(usize, Option<WindowPlacement>)>,
    },
    WindowListChanged,
    PlacementsChanged(Vec<usize>),
}

impl DesktopSnapshot {
    pub(super) fn observe(
        &mut self,
        screens: Vec<Screen>,
        placements: Vec<(WindowTarget, Option<WindowPlacement>)>,
    ) -> DesktopChange {
        if self.screens != screens {
            self.screens = screens;
            self.placements = placements;
            return DesktopChange::ScreensChanged { moved: Vec::new() };
        }
        let old_ids = self.placements.iter().map(|(target, _)| target);
        let new_ids = placements.iter().map(|(target, _)| target);
        if old_ids.ne(new_ids) {
            self.placements = placements;
            return DesktopChange::WindowListChanged;
        }
        let changed: Vec<usize> = self
            .placements
            .iter()
            .zip(placements.iter())
            .filter(|((_, old), (_, new))| old != new)
            .map(|((target, _), _)| target.hwnd)
            .collect();
        self.placements = placements;
        if changed.is_empty() {
            DesktopChange::None
        } else if changed.len() >= DESKTOP_QUEUE {
            // Show desktop can minimize many windows within a single poll.
            // Coalesce the burst instead of exhausting the placement queue.
            DesktopChange::WindowListChanged
        } else {
            DesktopChange::PlacementsChanged(changed)
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) struct WatchDesktop {
    rules: Vec<crate::ignore::IgnoreRule>,
}

impl WatchDesktop {
    pub(super) fn new(rules: Vec<crate::ignore::IgnoreRule>) -> Self {
        Self { rules }
    }

    pub(super) fn run(&self) -> iced::futures::channel::mpsc::Receiver<Message> {
        use iced::futures::{executor::block_on, SinkExt};

        let (mut sender, receiver) = iced::futures::channel::mpsc::channel(DESKTOP_QUEUE);
        let rules = self.rules.clone();
        std::thread::spawn(move || {
            let mut snapshot = DesktopSnapshot::default();
            while !sender.is_closed() {
                std::thread::sleep(std::time::Duration::from_millis(150));
                if sender.is_closed() {
                    break;
                }
                // Probe the ledger independently. Deliver this after an ordinary refresh,
                // which clears the status line, even if enumeration failed or was stable.
                let hidden_changed = win32::tray::hidden_changed();
                if let Ok(screens) = win32::enumerate_screens() {
                    let windows = win32::enumerate_windows_excluding(0, &screens, &rules);
                    let placements = windows
                        .iter()
                        .map(|win| (win.target(), win32::window_placement(win.hwnd)))
                        .collect();
                    // Back pressure belongs on this watcher thread. A temporarily
                    // full channel must not permanently stop desktop updates.
                    let message = match snapshot.observe(screens.clone(), placements) {
                        DesktopChange::None => None,
                        DesktopChange::ScreensChanged { .. } => {
                            Some(Message::DesktopScreensChanged(screens))
                        }
                        DesktopChange::WindowListChanged => Some(Message::DesktopWindowListChanged),
                        DesktopChange::PlacementsChanged(changed) => {
                            for hwnd in changed {
                                let placement = win32::window_placement(hwnd);
                                if block_on(
                                    sender.send(Message::DesktopWindowPlacement(hwnd, placement)),
                                )
                                .is_err()
                                {
                                    return;
                                }
                            }
                            None
                        }
                    };
                    if let Some(message) = message {
                        if block_on(sender.send(message)).is_err() {
                            break;
                        }
                    }
                }
                if hidden_changed && block_on(sender.send(Message::ReconcileHidden)).is_err() {
                    break;
                }
            }
        });
        receiver
    }
}

impl App {
    pub(super) fn refresh(&mut self) {
        drop(self.drag_end());
        self.last_click = None;
        self.menu.cancel();
        self.template_menu.cancel();
        self.arrange_preview = None;
        let selected = self.selected_window().map(WindowInfo::target);
        match win32::enumerate_screens() {
            Ok(screens) => {
                let screens_changed = self.screens != screens;
                self.screens = screens;
                self.windows =
                    win32::enumerate_windows_excluding(0, &self.screens, &self.ignore_rules);
                if screens_changed {
                    self.strip_offsets.clear();
                    self.last_move = None;
                    self.offscreen_panel = false;
                    self.previews.clear();
                }
                self.status.clear();
            }
            Err(error) => {
                self.status = self.failure("enumeration_failed", &error);
                self.screens.clear();
                self.windows.clear();
            }
        }
        self.previews.retain_windows(&self.windows);
        self.selected = selected
            .filter(|target| self.windows.iter().any(|win| win.target() == *target))
            .map(|target| target.hwnd);
        self.refresh_multi_select();
        if !self.ignore_rules.is_empty()
            && self.last_move.as_ref().is_some_and(|batch| {
                batch
                    .entries
                    .iter()
                    .any(|(target, _)| !self.windows.iter().any(|win| win.target() == *target))
            })
        {
            self.last_move = None;
        }
        self.layout_scroll = self.layout_scroll.min(self.layout_max_scroll());
        self.reveal_strip_items();
    }

    pub(super) fn sync_window(
        &mut self,
        hwnd: usize,
        placement: Option<WindowPlacement>,
    ) -> Task<Message> {
        let Some(index) = self.windows.iter().position(|win| win.hwnd == hwnd) else {
            return Task::none();
        };
        let Some(placement) = placement else {
            self.last_click = None;
            if self
                .drag
                .as_ref()
                .is_some_and(|drag| drag.hwnd == hwnd || drag.minimized)
            {
                self.drag = None;
            }
            let lost_target = self.menu.state.is_open_on(&self.windows[index].target());
            self.menu.cancel();
            self.windows.remove(index);
            self.layout_scroll = self.layout_scroll.min(self.layout_max_scroll());
            self.previews.remove(hwnd);
            if self.selected == Some(hwnd) {
                self.selected = None;
            }
            self.refresh_multi_select();
            self.reveal_strip_items();
            if lost_target {
                self.status = self.tr("target_stale").into();
            }
            return Task::none();
        };
        let screen = placement.screen_index(&self.screens);
        let win = &mut self.windows[index];
        let changed =
            win.rect != placement.rect || win.state != placement.state || win.screen != screen;
        let strip_changed = (win.state != placement.state || win.screen != screen)
            && (win.state == WindowState::Minimized || placement.state == WindowState::Minimized);
        if strip_changed {
            self.last_click = None;
            if self.drag.as_ref().is_some_and(|drag| drag.minimized) {
                self.drag = None;
            }
            if win.state != placement.state {
                self.previews.remove(hwnd);
            }
        }
        if win.screen != screen
            || (self.view.mode() == ViewMode::Layout
                && (strip_changed || (changed && self.menu.state.is_open_on(&win.target()))))
        {
            self.menu.cancel();
        }
        win.rect = placement.rect;
        win.state = placement.state;
        win.screen = screen;
        win.topmost = placement.topmost;
        if strip_changed {
            self.layout_scroll = self.layout_scroll.min(self.layout_max_scroll());
            self.reveal_strip_items();
        }
        if changed && !self.drag.as_ref().is_some_and(|drag| drag.hwnd == hwnd) {
            self.request_previews(Some(hwnd))
        } else {
            Task::none()
        }
    }
}

#[cfg(test)]
mod preview_tests {
    use super::*;
    use crate::app::preview::Preview;
    use crate::model::{Rect, WindowState};
    use iced::widget::image;

    fn screen(monitor: usize) -> Screen {
        Screen {
            monitor,
            rect: Rect {
                right: 1920,
                bottom: 1080,
                ..Rect::default()
            },
            primary: monitor == 1,
            work_rect: None,
            dpi: 96,
        }
    }

    #[test]
    fn desktop_snapshot_distinguishes_screens_list_and_placements() {
        assert_eq!(
            WatchDesktop::new(vec![crate::ignore::IgnoreRule::Program(
                "notepad.exe".into()
            )]),
            WatchDesktop::new(vec![crate::ignore::IgnoreRule::Program(
                "notepad.exe".into()
            )])
        );
        let mut snapshot = DesktopSnapshot::default();
        assert!(matches!(
            snapshot.observe(vec![screen(1)], vec![]),
            DesktopChange::ScreensChanged { .. }
        ));
        let first = vec![screen(1)];
        let original = WindowTarget { hwnd: 11, pid: 1 };
        let replacement = WindowTarget { hwnd: 11, pid: 2 };
        let other = WindowTarget { hwnd: 22, pid: 2 };
        let placement = WindowPlacement {
            rect: Rect {
                right: 800,
                bottom: 600,
                ..Rect::default()
            },
            monitor: 1,
            state: WindowState::Normal,
            topmost: false,
        };
        assert_eq!(
            snapshot.observe(first.clone(), vec![(original, Some(placement))]),
            DesktopChange::WindowListChanged
        );
        assert_eq!(
            snapshot.observe(first.clone(), vec![(replacement, Some(placement))]),
            DesktopChange::WindowListChanged
        );
        assert_eq!(
            snapshot.observe(first.clone(), vec![(replacement, Some(placement))]),
            DesktopChange::None
        );
        let restored = WindowPlacement {
            state: WindowState::Maximized,
            ..placement
        };
        assert_eq!(
            snapshot.observe(first.clone(), vec![(replacement, Some(restored))]),
            DesktopChange::PlacementsChanged(vec![11])
        );
        assert_eq!(
            snapshot.observe(first.clone(), vec![(replacement, None)]),
            DesktopChange::PlacementsChanged(vec![11])
        );
        assert_eq!(
            snapshot.observe(
                first.clone(),
                vec![(replacement, Some(placement)), (other, None)]
            ),
            DesktopChange::WindowListChanged
        );
        assert!(matches!(
            snapshot.observe(
                vec![screen(1), screen(2)],
                vec![(replacement, Some(placement))]
            ),
            DesktopChange::ScreensChanged { .. }
        ));
    }

    fn placement(width: i32, state: WindowState) -> WindowPlacement {
        WindowPlacement {
            rect: Rect {
                right: width,
                bottom: 720,
                ..Rect::default()
            },
            monitor: 1,
            state,
            topmost: false,
        }
    }

    #[test]
    fn resize_waits_for_stable_bounds_and_reports_once() {
        let mut snapshot = DesktopSnapshot::default();
        let target = WindowTarget { hwnd: 11, pid: 1 };
        for width in [800, 1010, 1280] {
            let change = snapshot.observe(
                vec![screen(1)],
                vec![(target, Some(placement(width, WindowState::Normal)))],
            );
            assert_ne!(change, DesktopChange::None);
        }
        assert_eq!(
            snapshot.observe(
                vec![screen(1)],
                vec![(target, Some(placement(1280, WindowState::Normal)))]
            ),
            DesktopChange::None
        );
        assert_eq!(
            snapshot.observe(
                vec![screen(1)],
                vec![(target, Some(placement(1280, WindowState::Maximized)))]
            ),
            DesktopChange::PlacementsChanged(vec![11])
        );
        assert_eq!(
            snapshot.observe(vec![screen(1)], vec![(target, None)]),
            DesktopChange::PlacementsChanged(vec![11])
        );
    }

    #[test]
    fn desktop_burst_of_minimizations_is_one_refresh() {
        let mut snapshot = DesktopSnapshot::default();
        let entries = |state| {
            (1..=24)
                .map(|hwnd| (WindowTarget { hwnd, pid: 1 }, Some(placement(640, state))))
                .collect()
        };
        let screens = vec![screen(1)];
        snapshot.observe(screens.clone(), entries(WindowState::Normal));
        assert_eq!(
            snapshot.observe(screens.clone(), entries(WindowState::Minimized)),
            DesktopChange::WindowListChanged
        );
        assert_eq!(
            snapshot.observe(screens, entries(WindowState::Minimized)),
            DesktopChange::None
        );
    }

    #[test]
    fn minimized_icon_requests_respect_exclusions_privacy_and_recycled_hwnds() {
        let mut app = App::default();
        app.windows.push(WindowInfo {
            hwnd: 24,
            pid: 12,
            title: "Fixture".into(),
            program: "editor.exe".into(),
            screen: 0,
            rect: placement(800, WindowState::Minimized).rect,
            state: WindowState::Minimized,
            topmost: false,
        });
        app.ignore_rules = crate::ignore::parse_rules("title:Fixture");
        let _ = app.capture_previews();
        assert!(app.previews.requests.is_empty());
        app.ignore_rules.clear();
        let _ = app.capture_previews();
        let original = app.previews.requests[&24].generation;
        let _ = app.capture_previews();
        assert_eq!(app.previews.requests[&24].generation, original);
        app.windows[0].pid += 1;
        let _ = app.capture_previews();
        assert_ne!(app.previews.requests[&24].generation, original);
        app.privacy_mode = crate::settings::PrivacyMode::Hidden;
        let _ = app.capture_previews();
        assert!(app.previews.frames.is_empty());
        assert_eq!(
            app.previews.requests[&24].source,
            crate::app::preview::Source::Icon
        );
    }

    #[test]
    fn minimizing_retires_capture_and_restoring_requests_a_new_frame() {
        let mut app = App::default();
        app.windows.push(WindowInfo {
            hwnd: 21,
            pid: 12,
            title: "Fixture".into(),
            program: "editor.exe".into(),
            screen: 0,
            rect: placement(800, WindowState::Normal).rect,
            state: WindowState::Normal,
            topmost: false,
        });
        let _ = app.capture_previews();
        let first = app.previews.requests[&21].generation;
        let _ = app.sync_window(21, Some(placement(800, WindowState::Minimized)));
        let request = &app.previews.requests[&21];
        assert_eq!(request.source, crate::app::preview::Source::Icon);
        let icon = request.generation;
        assert_ne!(first, icon);
        let _ = app.capture_previews();
        assert_eq!(app.previews.requests[&21].generation, icon);
        let _ = app.sync_window(21, Some(placement(800, WindowState::Normal)));
        assert_ne!(icon, app.previews.requests[&21].generation);
        assert_eq!(
            app.previews.requests[&21].source,
            crate::app::preview::Source::Normal
        );
    }

    #[test]
    fn full_snapshot_refresh_invalidates_changed_sources_and_drops_missing_targets() {
        let mut app = App::default();
        for hwnd in [1, 2, 3, 4, 5] {
            app.windows.push(WindowInfo {
                hwnd,
                pid: 1,
                title: "Shared".into(),
                program: "Fixture".into(),
                screen: 0,
                rect: placement(800, WindowState::Normal).rect,
                state: WindowState::Normal,
                topmost: false,
            });
        }
        let _ = app.capture_previews();
        let first = app.previews.generation;
        let handle = image::Handle::from_rgba(1, 1, vec![255; 4]);
        let stale = Preview {
            source: crate::app::preview::Source::Normal,
            list: handle.clone(),
            layout: handle,
            captured: true,
            icon: None,
        };
        for hwnd in 1..=5 {
            app.previews.accept(hwnd, first, stale.clone());
        }
        app.windows[0].pid = 2;
        app.windows[1].rect.bottom += 100;
        app.windows[2].state = WindowState::Minimized;
        app.windows.pop();
        app.previews.retain_windows(&app.windows);
        let _ = app.capture_previews();
        for hwnd in [1, 2, 3, 5] {
            app.previews.accept(hwnd, first, stale.clone());
            assert!(!app.previews.frames.contains_key(&hwnd), "stale {hwnd}");
        }
        assert!(!app.previews.requests.contains_key(&5));
        assert_eq!(app.previews.requests[&4].generation, first);
        assert_eq!(app.previews.frames[&4].layout, stale.layout);
    }

    #[test]
    fn changed_window_replaces_both_images_and_rejects_late_results() {
        let mut app = App::default();
        for hwnd in [1, 2] {
            app.windows.push(WindowInfo {
                hwnd,
                pid: 1,
                title: String::new(),
                program: String::new(),
                screen: 0,
                rect: placement(800, WindowState::Normal).rect,
                state: WindowState::Normal,
                topmost: false,
            });
        }
        let frame = |shade| {
            let handle = image::Handle::from_rgba(1, 1, vec![shade, shade, shade, 255]);
            Preview {
                source: crate::app::preview::Source::Normal,
                list: handle.clone(),
                layout: handle,
                captured: true,
                icon: None,
            }
        };
        let _ = app.capture_previews();
        let first = app.previews.requests[&1].generation;
        let _ = app.update(Message::PreviewReady(1, first, frame(10)));
        let maximized = Some(placement(1920, WindowState::Maximized));
        let _ = app.sync_window(1, maximized);
        let next = app.previews.requests[&1].generation;
        assert_ne!(first, next);
        assert_eq!(app.previews.requests[&2].generation, first);
        let updated = frame(200);
        let _ = app.update(Message::PreviewReady(1, next, updated.clone()));
        let _ = app.update(Message::PreviewReady(1, first, frame(20)));
        assert_eq!(app.previews.frames[&1].list, updated.list);
        assert_eq!(app.previews.frames[&1].layout, updated.layout);
        let _ = app.sync_window(1, maximized);
        assert_eq!(app.previews.requests[&1].generation, next);
        let _ = app.sync_window(1, Some(placement(800, WindowState::Normal)));
        assert_ne!(app.previews.requests[&1].generation, next);
        let _ = app.sync_window(1, None);
        let _ = app.update(Message::PreviewReady(1, next, updated));
        assert!(!app.previews.frames.contains_key(&1));
    }
}
