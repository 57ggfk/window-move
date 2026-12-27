use super::{App, Message, ViewMode};
use crate::model::{WindowInfo, WindowPlacement};
use crate::win32;
use iced::Task;

#[derive(Default)]
struct PlacementWatch {
    previous: Option<Option<WindowPlacement>>,
    reported: bool,
}

impl PlacementWatch {
    fn observe(&mut self, placement: Option<WindowPlacement>) -> bool {
        if self.previous != Some(placement) {
            self.previous = Some(placement);
            self.reported = false;
            return false;
        }
        !self.reported
    }
}

pub(super) fn watch_windows(handles: &[usize]) -> iced::futures::channel::mpsc::Receiver<Message> {
    let (mut sender, receiver) = iced::futures::channel::mpsc::channel(16);
    let mut watches: Vec<_> = handles
        .iter()
        .map(|&hwnd| (hwnd, PlacementWatch::default()))
        .collect();
    std::thread::spawn(move || {
        while !watches.is_empty() && !sender.is_closed() {
            std::thread::sleep(std::time::Duration::from_millis(150));
            for (hwnd, watch) in &mut watches {
                let placement = win32::window_placement(*hwnd);
                if watch.observe(placement) {
                    watch.reported = sender
                        .try_send(Message::WindowSettled(*hwnd, placement))
                        .is_ok();
                }
            }
        }
    });
    receiver
}

impl App {
    pub(super) fn refresh(&mut self) {
        drop(self.drag_end());
        self.menu.cancel();
        let selected = self.selected_window().map(WindowInfo::target);
        match win32::enumerate_screens() {
            Ok(screens) => {
                let screens_changed = self.screens != screens;
                self.screens = screens;
                self.windows = win32::enumerate_windows(0, &self.screens);
                if screens_changed {
                    self.offscreen_panel = false;
                }
                self.status.clear();
            }
            Err(error) => {
                self.status = format!("枚举失败: {error}");
                self.screens.clear();
                self.windows.clear();
            }
        }
        self.selected = selected
            .filter(|target| self.windows.iter().any(|win| win.target() == *target))
            .map(|target| target.hwnd);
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
            if lost_target {
                self.status = "目标窗口已失效，请重新选择".into();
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
        let mut watch = PlacementWatch::default();
        for width in [800, 1010, 1280] {
            assert!(!watch.observe(Some(placement(width, WindowState::Normal))));
        }
        let maximized = Some(placement(1280, WindowState::Maximized));
        assert!(!watch.observe(maximized));
        assert!(watch.observe(maximized));
        watch.reported = true;
        assert!(!watch.observe(maximized));
        assert!(!watch.observe(None));
        assert!(watch.observe(None));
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
