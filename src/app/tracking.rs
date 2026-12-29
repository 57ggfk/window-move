use super::{App, Message, ViewMode};
use crate::model::{Screen, WindowInfo, WindowPlacement};
use crate::win32;
use iced::Task;

#[derive(Default)]
struct DesktopSnapshot {
    screens: Vec<Screen>,
    placements: Vec<(usize, Option<WindowPlacement>)>,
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
        placements: Vec<(usize, Option<WindowPlacement>)>,
    ) -> DesktopChange {
        if self.screens != screens {
            self.screens = screens;
            self.placements = placements;
            return DesktopChange::ScreensChanged { moved: Vec::new() };
        }
        let old_ids: Vec<usize> = self.placements.iter().map(|(hwnd, _)| *hwnd).collect();
        let new_ids: Vec<usize> = placements.iter().map(|(hwnd, _)| *hwnd).collect();
        if old_ids != new_ids {
            self.placements = placements;
            return DesktopChange::WindowListChanged;
        }
        let changed: Vec<usize> = self
            .placements
            .iter()
            .zip(placements.iter())
            .filter(|((_, old), (_, new))| old != new)
            .map(|((hwnd, _), _)| *hwnd)
            .collect();
        self.placements = placements;
        if changed.is_empty() {
            DesktopChange::None
        } else {
            DesktopChange::PlacementsChanged(changed)
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) struct WatchDesktop {
    rules: Vec<crate::exclusion::ExclusionRule>,
}

impl WatchDesktop {
    pub(super) fn new(rules: Vec<crate::exclusion::ExclusionRule>) -> Self {
        Self { rules }
    }

    pub(super) fn run(&self) -> iced::futures::channel::mpsc::Receiver<Message> {
        let (mut sender, receiver) = iced::futures::channel::mpsc::channel(16);
        let rules = self.rules.clone();
        std::thread::spawn(move || {
            let mut snapshot = DesktopSnapshot::default();
            while !sender.is_closed() {
                std::thread::sleep(std::time::Duration::from_millis(150));
                if sender.is_closed() {
                    break;
                }
                let Ok(screens) = win32::enumerate_screens() else {
                    continue;
                };
                let windows = win32::enumerate_windows_excluding(0, &screens, &rules);
                let placements = windows
                    .iter()
                    .map(|win| (win.hwnd, win32::window_placement(win.hwnd)))
                    .collect();
                match snapshot.observe(screens.clone(), placements) {
                    DesktopChange::None => {}
                    DesktopChange::ScreensChanged { .. } => {
                        if sender
                            .try_send(Message::DesktopScreensChanged(screens))
                            .is_err()
                        {
                            break;
                        }
                    }
                    DesktopChange::WindowListChanged => {
                        if sender.try_send(Message::DesktopWindowListChanged).is_err() {
                            break;
                        }
                    }
                    DesktopChange::PlacementsChanged(changed) => {
                        let mut failed = false;
                        for hwnd in changed {
                            let placement = win32::window_placement(hwnd);
                            if sender
                                .try_send(Message::DesktopWindowPlacement(hwnd, placement))
                                .is_err()
                            {
                                failed = true;
                                break;
                            }
                        }
                        if failed {
                            break;
                        }
                    }
                }
            }
        });
        receiver
    }
}

impl App {
    pub(super) fn refresh(&mut self) {
        drop(self.drag_end());
        self.menu.cancel();
        self.template_menu.cancel();
        let selected = self.selected_window().map(WindowInfo::target);
        match win32::enumerate_screens() {
            Ok(screens) => {
                let screens_changed = self.screens != screens;
                self.screens = screens;
                self.windows =
                    win32::enumerate_windows_excluding(0, &self.screens, &self.exclude_rules);
                if screens_changed {
                    self.offscreen_panel = false;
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
            let lost_target = self.menu.state.is_open_on(&self.windows[index].target());
            self.menu.cancel();
            self.windows.remove(index);
            self.previews.remove(hwnd);
            if self.selected == Some(hwnd) {
                self.selected = None;
            }
            self.multi_select.selected.retains_existing(&self.windows);
            if lost_target {
                self.status = self.tr("target_stale").into();
            }
            return Task::none();
        };
        let screen = placement.screen_index(&self.screens);
        let win = &mut self.windows[index];
        let changed =
            win.rect != placement.rect || win.state != placement.state || win.screen != screen;
        if win.screen != screen
            || (self.view.mode() == ViewMode::Layout
                && changed
                && self.menu.state.is_open_on(&win.target()))
        {
            self.menu.cancel();
        }
        win.rect = placement.rect;
        win.state = placement.state;
        win.screen = screen;
        win.topmost = placement.topmost;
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
            WatchDesktop::new(vec![crate::exclusion::ExclusionRule::Program(
                "notepad.exe".into()
            )]),
            WatchDesktop::new(vec![crate::exclusion::ExclusionRule::Program(
                "notepad.exe".into()
            )])
        );
        let mut snapshot = DesktopSnapshot::default();
        assert!(matches!(
            snapshot.observe(vec![screen(1)], vec![]),
            DesktopChange::ScreensChanged { .. }
        ));
        let first = vec![screen(1)];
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
            snapshot.observe(first.clone(), vec![(11, Some(placement))]),
            DesktopChange::WindowListChanged
        );
        assert_eq!(
            snapshot.observe(first.clone(), vec![(11, Some(placement))]),
            DesktopChange::None
        );
        let restored = WindowPlacement {
            state: WindowState::Maximized,
            ..placement
        };
        assert_eq!(
            snapshot.observe(first.clone(), vec![(11, Some(restored))]),
            DesktopChange::PlacementsChanged(vec![11])
        );
        assert_eq!(
            snapshot.observe(first.clone(), vec![(11, None)]),
            DesktopChange::PlacementsChanged(vec![11])
        );
        assert_eq!(
            snapshot.observe(first.clone(), vec![(11, Some(placement)), (22, None)]),
            DesktopChange::WindowListChanged
        );
        assert!(matches!(
            snapshot.observe(vec![screen(1), screen(2)], vec![(11, Some(placement))]),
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
        for width in [800, 1010, 1280] {
            let change = snapshot.observe(
                vec![screen(1)],
                vec![(11, Some(placement(width, WindowState::Normal)))],
            );
            assert_ne!(change, DesktopChange::None);
        }
        assert_eq!(
            snapshot.observe(
                vec![screen(1)],
                vec![(11, Some(placement(1280, WindowState::Normal)))]
            ),
            DesktopChange::None
        );
        assert_eq!(
            snapshot.observe(
                vec![screen(1)],
                vec![(11, Some(placement(1280, WindowState::Maximized)))]
            ),
            DesktopChange::PlacementsChanged(vec![11])
        );
        assert_eq!(
            snapshot.observe(vec![screen(1)], vec![(11, None)]),
            DesktopChange::PlacementsChanged(vec![11])
        );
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
