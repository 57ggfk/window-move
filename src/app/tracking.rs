use super::{App, Message, ViewMode};
use crate::model::{Screen, WindowInfo, WindowPlacement, WindowState, WindowTarget};
use crate::win32;
use iced::Task;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

const DESKTOP_QUEUE: usize = 16;
type Observation = (WindowTarget, Option<WindowPlacement>);

#[derive(Clone, Debug, Default)]
pub(super) struct DesktopSnapshot {
    screens: Vec<Screen>,
    placements: HashMap<WindowTarget, Option<WindowPlacement>>,
    order: Option<Vec<WindowTarget>>,
    foreground: Option<WindowTarget>,
}

#[derive(Debug, PartialEq, Eq)]
enum DesktopChange {
    None,
    ScreensChanged,
    WindowListChanged,
    Changed {
        placements: Vec<Observation>,
        reordered: bool,
    },
}

impl DesktopSnapshot {
    fn observe(
        &mut self,
        screens: Vec<Screen>,
        placements: Vec<Observation>,
        order: Option<Vec<WindowTarget>>,
    ) -> DesktopChange {
        let foreground = self.foreground.clone();
        self.observe_with_foreground(screens, placements, order, foreground)
            .0
    }

    fn observe_with_foreground(
        &mut self,
        screens: Vec<Screen>,
        placements: Vec<Observation>,
        order: Option<Vec<WindowTarget>>,
        foreground: Option<WindowTarget>,
    ) -> (DesktopChange, bool) {
        let foreground_changed = self.foreground != foreground;
        self.foreground = foreground;
        let reordered = order.is_some() && self.order != order;
        // After an incomplete chain the next complete sample must be delivered,
        // even if it has returned to the previous order.
        self.order = order;
        let screens_changed = self.screens != screens;
        self.screens = screens;
        let mut changed = Vec::new();
        let mut members_changed = placements.len() != self.placements.len();
        for &(target, position) in &placements {
            match self.placements.get(&target) {
                None => members_changed = true,
                Some(&old) if position != old => changed.push((target, position)),
                _ => {}
            }
        }
        self.placements = placements.into_iter().collect();
        let change = if screens_changed {
            DesktopChange::ScreensChanged
        } else if members_changed || changed.len() >= DESKTOP_QUEUE {
            // Show desktop can minimize many windows within a single poll.
            DesktopChange::WindowListChanged
        } else if reordered || !changed.is_empty() {
            DesktopChange::Changed {
                placements: changed,
                reordered,
            }
        } else {
            DesktopChange::None
        };
        (change, foreground_changed)
    }
}

#[derive(Clone, Debug)]
pub(super) struct WatchDesktop {
    rules: Vec<crate::ignore::IgnoreRule>,
    recheck: Arc<AtomicBool>,
    check_previews: Arc<AtomicBool>,
}

// A retry is consumed by the existing watcher, without restarting its polling loop.
impl std::hash::Hash for WatchDesktop {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.rules.hash(state);
    }
}

impl WatchDesktop {
    pub(super) fn new(app: &App) -> Self {
        Self {
            rules: app.ignore_rules.clone(),
            recheck: app.recheck_order.clone(),
            check_previews: app.previews.recheck.clone(),
        }
    }

    pub(super) fn run(&self) -> iced::futures::channel::mpsc::Receiver<Message> {
        use iced::futures::{executor::block_on, SinkExt};

        let (mut sender, receiver) = iced::futures::channel::mpsc::channel(DESKTOP_QUEUE);
        let rules = self.rules.clone();
        let recheck = self.recheck.clone();
        let check_previews = self.check_previews.clone();
        std::thread::spawn(move || {
            let mut snapshot = DesktopSnapshot::default();
            let mut blocked = std::collections::HashSet::new();
            while !sender.is_closed() {
                std::thread::sleep(std::time::Duration::from_millis(150));
                if sender.is_closed() {
                    break;
                }
                // Probe the ledger independently. Deliver this after an ordinary refresh,
                // which clears the status line, even if enumeration failed or was stable.
                let hidden_changed = win32::tray::hidden_changed();
                // A pending capture must also release the manager's temporary
                // paint style during display reconfiguration.
                let sampled_at = std::time::Instant::now();
                let mut check = check_previews.swap(false, Ordering::Relaxed);
                if let Ok(screens) = win32::enumerate_screens() {
                    let reconcile = recheck.swap(false, Ordering::Relaxed);
                    let windows = win32::enumerate_windows_excluding(0, &screens, &rules);
                    // Display affinity can change without any placement or order event.
                    let denied: std::collections::HashSet<_> = windows
                        .iter()
                        .filter(|w| !win32::capture_allowed(w.hwnd))
                        .map(WindowInfo::target)
                        .collect();
                    let order = win32::window_z_order(&windows);
                    let placements = windows
                        .iter()
                        .map(|win| (win.target(), win32::window_placement(win.hwnd)))
                        .collect();
                    let previous_foreground = snapshot.foreground.clone();
                    let foreground = win32::foreground_window_target();
                    // Back pressure belongs on this watcher thread. A temporarily
                    // full channel must not permanently stop desktop updates.
                    let (change, _) =
                        snapshot.observe_with_foreground(screens, placements, order, foreground);
                    let foreground_changed = snapshot.foreground != previous_foreground;
                    let message = match change {
                        DesktopChange::WindowListChanged => Some(Message::DesktopWindowListChanged),
                        DesktopChange::ScreensChanged => {
                            Some(Message::DesktopBaseline(snapshot.clone()))
                        }
                        _ if reconcile => Some(Message::DesktopBaseline(snapshot.clone())),
                        DesktopChange::None => None,
                        DesktopChange::Changed {
                            placements,
                            reordered,
                        } => Some(Message::DesktopChanged {
                            placements,
                            reordered,
                        }),
                    };
                    let foreground_covered = matches!(
                        message,
                        Some(Message::DesktopBaseline(_) | Message::DesktopWindowListChanged)
                    );
                    if let Some(message) = message {
                        if block_on(sender.send(message)).is_err() {
                            break;
                        }
                    }
                    if foreground_changed && !foreground_covered {
                        if block_on(
                            sender.send(Message::ForegroundChanged(snapshot.foreground.clone())),
                        )
                        .is_err()
                        {
                            break;
                        }
                    }
                    check |= !denied.is_subset(&blocked);
                    blocked = denied;
                }
                if check && block_on(sender.send(Message::CheckPreviews(sampled_at))).is_err() {
                    break;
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
    // The first poll can differ from the UI's enumeration even with identical
    // monitors. Compare the complete baseline once, then consume watcher deltas.
    pub(super) fn reconcile_desktop(&mut self, snapshot: DesktopSnapshot) -> Task<Message> {
        self.foreground = snapshot.foreground.clone();
        if self.screens != snapshot.screens {
            return self.update(Message::DesktopScreensChanged(snapshot.screens));
        }
        if self.windows.len() != snapshot.placements.len() {
            return self.update(Message::DesktopWindowListChanged);
        }
        let mut changed = Vec::new();
        for win in &self.windows {
            let Some(&placement) = snapshot.placements.get(&win.target()) else {
                return self.update(Message::DesktopWindowListChanged);
            };
            if placement.is_none_or(|p| {
                p.rect != win.rect
                    || p.state != win.state
                    || p.topmost != win.topmost
                    || p.screen_index(&self.screens) != win.screen
            }) {
                changed.push((win.target(), placement));
            }
        }
        self.desktop_changed(changed, true)
    }

    pub(super) fn sync_foreground(&mut self) {
        self.foreground = win32::foreground_window_target();
    }

    pub(super) fn sync_z_order(&mut self) {
        // A local action may change the order and be reversed between two polls.
        // Have the next poll reconcile even if its own baseline appears unchanged.
        self.recheck_order.store(true, Ordering::Relaxed);
        self.read_z_order();
    }

    fn read_z_order(&mut self) {
        if self.drag.is_some() {
            self.z_order_deferred = true;
            return;
        }
        self.z_order_deferred = false;
        let order = win32::window_z_order(&self.windows).unwrap_or_else(|| {
            self.recheck_order.store(true, Ordering::Relaxed);
            crate::layout::layout_front_to_back(&self.windows, &self.z_order)
                .into_iter()
                .map(WindowInfo::target)
                .collect()
        });
        self.set_z_order(order);
    }

    pub(super) fn set_z_order(&mut self, order: Vec<WindowTarget>) {
        if self.z_order == order {
            return;
        }
        self.z_order = order;
        if self.view.mode() == ViewMode::Layout {
            // Retire queued opens as well. A menu on an unaffected card or
            // minimized strip can stay open when another screen reorders.
            let hit_unchanged = self.menu.state.position().is_some_and(|point| {
                let bounds = iced::Rectangle::with_size(self.layout_viewport);
                let hit = self.layout_canvas().hit(point.x, point.y, bounds);
                self.menu
                    .state
                    .target()
                    .is_some_and(|target| hit == Some(target.hwnd))
            });
            if !hit_unchanged {
                self.menu.cancel();
            }
        }
    }

    pub(super) fn desktop_changed(
        &mut self,
        placements: Vec<Observation>,
        reordered: bool,
    ) -> Task<Message> {
        let mut tasks = Vec::new();
        for (target, placement) in placements {
            if !self.windows.iter().any(|win| win.target() == target) {
                continue;
            }
            if let Some(drag) = self
                .drag
                .as_ref()
                .filter(|drag| drag.hwnd == target.hwnd && !drag.minimized)
            {
                if !drag.list && placement.is_none() && !win32::is_current(target) {
                    tasks.push(self.sync_window(target.hwnd, None));
                }
                continue;
            }
            // The watcher can have sampled before a synchronous move, undo or HWND reuse.
            if win32::window_placement(target.hwnd) == placement
                && (placement.is_none() || win32::is_current(target))
            {
                tasks.push(self.apply_placement(target.hwnd, placement, true));
            }
        }
        if reordered {
            // A queued change is a signal, never an instruction to replay an old order.
            self.read_z_order();
        }
        Task::batch(tasks)
    }

    pub(super) fn refresh(&mut self) {
        self.finish_drag();
        self.last_click = None;
        self.menu.cancel();
        self.arrange_preview = None;
        let selected = self.selected_window().map(WindowInfo::target);
        match win32::enumerate_screens() {
            Ok(screens) => {
                let screens_changed = self.screens != screens;
                self.screens = screens;
                let windows =
                    win32::enumerate_windows_excluding(0, &self.screens, &self.ignore_rules);
                // Membership changes can coincide with a translation. A full
                // observation supersedes the placement delta for that poll.
                if !screens_changed && self.preview_source() == super::preview::Source::Glass {
                    let previous: HashMap<_, _> =
                        self.windows.iter().map(|w| (w.target(), w.rect)).collect();
                    let now = std::time::Instant::now();
                    for win in &windows {
                        if win.state != WindowState::Minimized
                            && previous
                                .get(&win.target())
                                .is_some_and(|rect| *rect != win.rect)
                        {
                            self.previews.defer(win, &self.ignore_rules, now, false);
                        }
                    }
                }
                self.windows = windows;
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
        self.sync_z_order();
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
        self.sync_foreground();
    }

    pub(super) fn sync_window(
        &mut self,
        hwnd: usize,
        placement: Option<WindowPlacement>,
    ) -> Task<Message> {
        self.apply_placement(hwnd, placement, false)
    }

    fn apply_placement(
        &mut self,
        hwnd: usize,
        placement: Option<WindowPlacement>,
        external: bool,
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
                self.cancel_drag();
            }
            let lost_target = self.menu.state.is_open_on(&self.windows[index].target());
            self.menu.cancel();
            let removed = self.windows.remove(index);
            self.z_order.retain(|target| *target != removed.target());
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
        let source = self.preview_source();
        let win = &mut self.windows[index];
        let state_changed = win.state != placement.state;
        let crossed = win.screen != screen;
        let restored = state_changed && placement.state == WindowState::Normal;
        let changed = win.rect != placement.rect || state_changed || crossed;
        let strip_changed = (state_changed || crossed)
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
        if crossed
            || (self.view.mode() == ViewMode::Layout
                && (strip_changed || (changed && self.menu.state.is_open_on(&win.target()))))
        {
            self.menu.cancel();
        }
        win.rect = placement.rect;
        win.state = placement.state;
        win.screen = screen;
        win.topmost = placement.topmost;
        if restored && self.drag.is_some() {
            self.z_order_deferred = true;
        }
        if strip_changed {
            self.layout_scroll = self.layout_scroll.min(self.layout_max_scroll());
            self.reveal_strip_items();
        }
        let drag = self.drag.as_ref().filter(|drag| drag.hwnd == hwnd);
        let dragging = drag.is_some();
        if (dragging || (changed && (external || state_changed)))
            && matches!(
                source.for_window(&self.windows[index]),
                super::preview::Source::Glass | super::preview::Source::Normal
            )
        {
            self.previews.defer(
                &self.windows[index],
                &self.ignore_rules,
                std::time::Instant::now(),
                crossed
                    && self.show_cross_screen_drag_thumbnail
                    && drag.is_some_and(|drag| drag.moved && !drag.list && !drag.minimized),
            );
            return Task::none();
        }
        if changed && !dragging {
            return self.request_previews(Some(hwnd));
        }
        Task::none()
    }
}

#[cfg(test)]
mod preview_tests {
    use super::*;
    use crate::app::preview::Preview;
    use crate::model::{Rect, WindowState};
    use iced::widget::image;

    impl DesktopSnapshot {
        fn sample(&mut self, screens: Vec<Screen>, entries: Vec<Observation>) -> DesktopChange {
            let order = entries.iter().map(|entry| entry.0).collect();
            self.observe(screens, entries, Some(order))
        }
    }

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
        let hash = |app: &App| {
            use std::hash::{Hash, Hasher};
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            WatchDesktop::new(app).hash(&mut hasher);
            hasher.finish()
        };
        let mut app = App::default();
        let start = hash(&app);
        app.recheck_order.store(true, Ordering::Relaxed);
        assert_eq!(start, hash(&app));
        app.ignore_rules = crate::ignore::parse_rules("program:notepad.exe");
        assert_ne!(start, hash(&app));
        let mut snapshot = DesktopSnapshot::default();
        assert!(matches!(
            snapshot.sample(vec![screen(1)], vec![]),
            DesktopChange::ScreensChanged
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
            snapshot.sample(first.clone(), vec![(original, Some(placement))]),
            DesktopChange::WindowListChanged
        );
        assert_eq!(
            snapshot.sample(first.clone(), vec![(replacement, Some(placement))]),
            DesktopChange::WindowListChanged
        );
        assert_eq!(
            snapshot.sample(first.clone(), vec![(replacement, Some(placement))]),
            DesktopChange::None
        );
        let restored = WindowPlacement {
            state: WindowState::Maximized,
            ..placement
        };
        assert_eq!(
            snapshot.sample(first.clone(), vec![(replacement, Some(restored))]),
            DesktopChange::Changed {
                placements: vec![(replacement, Some(restored))],
                reordered: false
            }
        );
        assert_eq!(
            snapshot.sample(first.clone(), vec![(replacement, None)]),
            DesktopChange::Changed {
                placements: vec![(replacement, None)],
                reordered: false
            }
        );
        assert_eq!(
            snapshot.sample(
                first.clone(),
                vec![(replacement, Some(placement)), (other, None)]
            ),
            DesktopChange::WindowListChanged
        );
        assert!(matches!(
            snapshot.sample(
                vec![screen(1), screen(2)],
                vec![(replacement, Some(placement))]
            ),
            DesktopChange::ScreensChanged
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
            let change = snapshot.sample(
                vec![screen(1)],
                vec![(target, Some(placement(width, WindowState::Normal)))],
            );
            assert_ne!(change, DesktopChange::None);
        }
        assert_eq!(
            snapshot.sample(
                vec![screen(1)],
                vec![(target, Some(placement(1280, WindowState::Normal)))]
            ),
            DesktopChange::None
        );
        assert_eq!(
            snapshot.sample(
                vec![screen(1)],
                vec![(target, Some(placement(1280, WindowState::Maximized)))]
            ),
            DesktopChange::Changed {
                placements: vec![(target, Some(placement(1280, WindowState::Maximized)))],
                reordered: false
            }
        );
        assert_eq!(
            snapshot.sample(vec![screen(1)], vec![(target, None)]),
            DesktopChange::Changed {
                placements: vec![(target, None)],
                reordered: false
            }
        );
    }

    #[test]
    fn reordering_does_not_hide_a_simultaneous_move() {
        let mut snapshot = DesktopSnapshot::default();
        let a = WindowTarget { hwnd: 1, pid: 10 };
        let b = WindowTarget { hwnd: 2, pid: 20 };
        let p = placement(640, WindowState::Normal);
        let mut moved = p;
        moved.rect.left += 20;
        moved.rect.right += 20;
        snapshot.sample(vec![screen(1)], vec![(a, Some(p)), (b, Some(p))]);
        assert_eq!(
            snapshot.sample(vec![screen(1)], vec![(b, Some(p)), (a, Some(moved))]),
            DesktopChange::Changed {
                placements: vec![(a, Some(moved))],
                reordered: true
            }
        );
    }

    #[test]
    fn z_order_is_independent_of_callback_order_and_retries_incomplete_chains() {
        let mut snapshot = DesktopSnapshot::default();
        let a = WindowTarget { hwnd: 1, pid: 10 };
        let b = WindowTarget { hwnd: 2, pid: 20 };
        let p = placement(640, WindowState::Normal);
        let callbacks = vec![(a, Some(p)), (b, Some(p))];
        snapshot.sample(vec![screen(1)], callbacks.clone());
        let reversed = vec![(b, Some(p)), (a, Some(p))];
        assert_eq!(
            snapshot.observe(vec![screen(1)], reversed, Some(vec![a, b])),
            DesktopChange::None
        );
        let reordered = DesktopChange::Changed {
            placements: vec![],
            reordered: true,
        };
        assert_eq!(
            snapshot.observe(vec![screen(1)], callbacks.clone(), Some(vec![b, a])),
            reordered
        );
        assert_eq!(
            snapshot.observe(vec![screen(1)], callbacks.clone(), None),
            DesktopChange::None
        );
        assert_eq!(
            snapshot.observe(vec![screen(1)], callbacks, Some(vec![b, a])),
            reordered
        );
        let pinned = WindowPlacement { topmost: true, ..p };
        let minimized = WindowPlacement {
            state: WindowState::Minimized,
            ..p
        };
        let changes = vec![(a, Some(pinned)), (b, Some(minimized))];
        assert_eq!(
            snapshot.sample(vec![screen(1)], changes.clone()),
            DesktopChange::Changed {
                placements: changes,
                reordered: true
            }
        );
    }

    #[test]
    fn late_placement_cannot_remove_a_reused_handle_or_undo_a_move() {
        let mut app = App::default();
        let target = WindowTarget { hwnd: 0, pid: 32 };
        let old = WindowTarget { pid: 31, ..target };
        let p = placement(640, WindowState::Normal);
        app.windows.push(WindowInfo {
            hwnd: target.hwnd,
            pid: target.pid,
            title: "Fixture".into(),
            program: "editor.exe".into(),
            screen: 0,
            rect: p.rect,
            state: p.state,
            topmost: false,
        });
        app.z_order.push(target);
        let stale = placement(320, WindowState::Minimized);
        let task = app.update(Message::DesktopChanged {
            placements: vec![(old, None), (target, Some(stale))],
            reordered: true,
        });
        assert_eq!(task.units(), 0);
        assert_eq!(app.windows[0].rect, p.rect);
        assert_eq!(app.z_order, [target]);
        assert!(app.recheck_order.load(Ordering::Relaxed));
    }

    #[test]
    fn desktop_burst_of_minimizations_is_one_refresh() {
        let mut snapshot = DesktopSnapshot::default();
        let entries = |state| {
            (1..=24)
                .map(|hwnd| (WindowTarget { hwnd, pid: 1 }, Some(placement(640, state))))
                .collect::<Vec<_>>()
        };
        let screens = vec![screen(1)];
        snapshot.sample(screens.clone(), entries(WindowState::Normal));
        let mut minimized = entries(WindowState::Minimized);
        minimized.reverse();
        assert_eq!(
            snapshot.sample(screens.clone(), minimized.clone()),
            DesktopChange::WindowListChanged
        );
        assert_eq!(snapshot.sample(screens, minimized), DesktopChange::None);
    }

    #[test]
    fn foreground_change_is_independent_of_order_and_placements() {
        let mut snapshot = DesktopSnapshot::default();
        let screens = vec![screen(1)];
        let a = WindowTarget { hwnd: 1, pid: 10 };
        let b = WindowTarget { hwnd: 2, pid: 20 };
        let p = placement(640, WindowState::Normal);
        let entries = vec![(a, Some(p)), (b, Some(p))];
        let order = Some(vec![b, a]);

        let (change, foreground_changed) =
            snapshot.observe_with_foreground(screens.clone(), entries.clone(), order.clone(), None);
        assert_eq!(change, DesktopChange::ScreensChanged);
        assert!(!foreground_changed);

        let (change, foreground_changed) = snapshot.observe_with_foreground(
            screens.clone(),
            entries.clone(),
            order.clone(),
            Some(a),
        );
        assert_eq!(change, DesktopChange::None);
        assert!(foreground_changed);
        assert_eq!(snapshot.foreground, Some(a));

        let (change, foreground_changed) = snapshot.observe_with_foreground(
            screens.clone(),
            entries.clone(),
            order.clone(),
            Some(b),
        );
        assert_eq!(change, DesktopChange::None);
        assert!(foreground_changed);
        assert_eq!(snapshot.foreground, Some(b));

        let (change, foreground_changed) =
            snapshot.observe_with_foreground(screens, entries, order, Some(b));
        assert_eq!(change, DesktopChange::None);
        assert!(!foreground_changed);
    }

    #[test]
    fn baseline_and_foreground_messages_update_without_capture() {
        let mut app = App::default();
        app.screens = vec![screen(1)];
        let target = WindowTarget { hwnd: 11, pid: 10 };
        let p = placement(640, WindowState::Normal);
        app.windows.push(WindowInfo {
            hwnd: target.hwnd,
            pid: target.pid,
            title: "Fixture".into(),
            program: "fixture.exe".into(),
            screen: 0,
            rect: p.rect,
            state: p.state,
            topmost: p.topmost,
        });
        app.z_order.push(target);
        let mut snapshot = DesktopSnapshot::default();
        snapshot.observe_with_foreground(
            app.screens.clone(),
            vec![(target, Some(p))],
            Some(vec![target]),
            Some(target),
        );
        let generation = app.previews.generation;
        let _ = app.update(Message::DesktopBaseline(snapshot));
        assert_eq!(app.foreground, Some(target));
        assert_eq!(app.previews.generation, generation);

        let other = WindowTarget { hwnd: 22, pid: 20 };
        let _ = app.update(Message::ForegroundChanged(Some(other)));
        assert_eq!(app.foreground, Some(other));
        assert_eq!(app.previews.generation, generation);
    }

    #[test]
    fn focus_and_blur_resync_the_real_foreground() {
        let mut app = App::default();
        let stale = WindowTarget { hwnd: 11, pid: 10 };
        app.foreground = Some(stale);
        let _ = app.update(Message::Focus);
        assert_eq!(app.foreground, win32::foreground_window_target());
        app.foreground = Some(stale);
        let _ = app.update(Message::Blur);
        assert_eq!(app.foreground, win32::foreground_window_target());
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
        assert!(!app.previews.requests.contains_key(&21));
        let _ = app.check_previews(std::time::Instant::now() + std::time::Duration::from_secs(2));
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
    fn glass_settling_survives_other_windows_and_is_cancelled_by_mode_changes() {
        let mut app = App {
            privacy_mode: crate::settings::PrivacyMode::Glass,
            ..App::default()
        };
        app.screens.push(screen(1));
        let mut moved = placement(800, WindowState::Normal);
        for hwnd in [41, 42] {
            app.windows.push(WindowInfo {
                hwnd,
                pid: 1,
                title: "Fixture".into(),
                program: "Synthetic".into(),
                screen: 0,
                rect: moved.rect,
                state: moved.state,
                topmost: false,
            });
        }
        let _ = app.capture_previews();
        let sibling = app.previews.requests[&42].generation;
        for _ in 0..4 {
            moved.rect.left += 1;
            moved.rect.right += 1;
            assert_eq!(app.apply_placement(41, Some(moved), true).units(), 0);
            assert_eq!(app.capture_previews().units(), 0);
            assert_eq!(app.previews.requests[&42].generation, sibling);
        }
        app.privacy_mode = crate::settings::PrivacyMode::Hidden;
        let _ = app.capture_previews();
        assert_eq!(
            app.check_previews(std::time::Instant::now() + std::time::Duration::from_secs(2))
                .units(),
            0
        );
        assert!(app
            .previews
            .requests
            .values()
            .all(|r| r.source == crate::app::preview::Source::Icon));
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
        // Synthetic HWNDs exercise the cache directly. Live delivery and permission
        // changes are exercised on a private desktop in rendering/previews.rs.
        assert!(app.previews.accept(1, first, frame(10)));
        let maximized = Some(placement(1920, WindowState::Maximized));
        let work = app.sync_window(1, maximized);
        assert_eq!(work.units(), 0);
        assert!(!app.previews.frames.contains_key(&1));
        assert!(!app.previews.requests.contains_key(&1));
        assert_eq!(app.previews.requests[&2].generation, first);
        app.windows.retain(|win| win.hwnd == 1);
        let _ = app.check_previews(std::time::Instant::now() + std::time::Duration::from_secs(2));
        let next = app.previews.requests[&1].generation;
        assert_ne!(first, next);
        let updated = frame(200);
        assert!(app.previews.accept(1, next, updated.clone()));
        assert!(!app.previews.accept(1, first, frame(20)));
        assert_eq!(app.previews.frames[&1].list, updated.list);
        assert_eq!(app.previews.frames[&1].layout, updated.layout);
        let _ = app.sync_window(1, maximized);
        assert_eq!(app.previews.requests[&1].generation, next);
        let work = app.sync_window(1, Some(placement(800, WindowState::Normal)));
        assert_eq!(work.units(), 0);
        assert!(!app.previews.requests.contains_key(&1));
        assert!(!app.previews.frames.contains_key(&1));
        let _ = app.check_previews(std::time::Instant::now() + std::time::Duration::from_secs(2));
        let restored = app.previews.requests[&1].generation;
        assert_ne!(restored, next);
        let _ = app.sync_window(1, None);
        assert!(!app.previews.requests.contains_key(&1));
        assert!(!app.previews.accept(1, next, updated));
        assert!(!app.previews.frames.contains_key(&1));
    }
}
