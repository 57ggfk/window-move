use super::{App, Message};
use crate::layout::canvas_to_screen_with_origin;
use crate::model::{Rect, WindowPlacement, WindowState, WindowTarget};
use crate::win32;
use iced::{Size, Task};

#[derive(Clone)]
pub(super) struct Drag {
    pub(super) hwnd: usize,
    // Keep the offset in real pixels so rounding the drawn card cannot shift the window.
    pub(super) grab: (i32, i32),
    maximized_size: Option<(i32, i32)>,
    // Cursor position where the press started (canvas px).
    start: (f32, f32),
    pub(super) moved: bool,
    // Last virtual-screen position applied to the real window.
    pub(super) target: Option<(i32, i32)>,
    window: WindowTarget,
    before: Option<win32::WindowPosition>,
    after: Option<WindowPlacement>,
}

impl Drag {
    fn should_move(&self, x: f32, y: f32) -> bool {
        self.moved || (x - self.start.0).abs() + (y - self.start.1).abs() >= 4.0
    }

    fn grab_in(&self, rect: Rect) -> (i32, i32) {
        let Some((width, height)) = self.maximized_size else {
            return self.grab;
        };
        let (x, y) = self.grab;
        if (0..rect.width()).contains(&x) && (0..rect.height()).contains(&y) {
            return self.grab;
        }
        // Scale from the press each time, so subsequent moves cannot compound rounding.
        let project = |offset: i32, from: i32, to: i32| {
            let scaled = (offset as f64 * to as f64 / from.max(1) as f64).round() as i32;
            scaled.clamp(0, to.max(1) - 1)
        };
        (
            project(x, width, rect.width()),
            project(y, height, rect.height()),
        )
    }
}

impl App {
    pub(super) fn drag_start(&mut self, hwnd: usize, cx: f32, cy: f32, viewport: Size) {
        let Some(win) = self.windows.iter().find(|w| w.hwnd == hwnd) else {
            return;
        };
        self.status.clear();
        self.selected = Some(hwnd);
        self.layout_viewport = viewport;
        let (geo, _) = self.layout_geo();
        let (px, py) = geo.screen_point(win.screen, cx, cy);
        self.drag = Some(Drag {
            hwnd,
            grab: (px - win.rect.left, py - win.rect.top),
            maximized_size: (win.state == WindowState::Maximized)
                .then(|| (win.rect.width(), win.rect.height())),
            start: (cx, cy),
            moved: false,
            target: None,
            window: win.target(),
            before: None,
            after: None,
        });
    }

    pub(super) fn drag_move_live(&mut self, x: f32, y: f32, viewport: Size) -> Task<Message> {
        let Some(drag) = self.drag.as_ref() else {
            return Task::none();
        };
        let window = drag.window;
        let mut snapshot = drag.before;
        let task = self.drag_move(x, y, viewport, |hwnd, position| {
            if !win32::is_current(window) {
                return Err(std::io::Error::other("目标窗口已失效"));
            }
            if snapshot.is_none() {
                snapshot = Some(win32::capture_position(
                    window,
                    &win32::enumerate_screens()?,
                )?);
            }
            win32::move_window_with(hwnd, position)
        });
        if let Some(drag) = self.drag.as_mut() {
            drag.before = snapshot;
        }
        task
    }

    pub(super) fn drag_move(
        &mut self,
        x: f32,
        y: f32,
        viewport: Size,
        move_to: impl FnOnce(usize, &dyn Fn(Rect) -> (i32, i32)) -> std::io::Result<WindowPlacement>,
    ) -> Task<Message> {
        let Some(drag) = self.drag.as_mut() else {
            return Task::none();
        };
        if !drag.should_move(x, y) {
            return Task::none();
        }
        drag.moved = true;
        let drag = drag.clone();
        let hwnd = drag.hwnd;
        self.layout_viewport = viewport;
        let (geo, _) = self.layout_geo();
        // The cursor can be on screen while a maximized window's frame extends past it.
        let Some((_, px, py)) = canvas_to_screen_with_origin(&geo, x, y) else {
            return Task::none();
        };
        match move_to(hwnd, &|rect| {
            let (gx, gy) = drag.grab_in(rect);
            (px - gx, py - gy)
        }) {
            Ok(placement) => {
                if let Some(drag) = self.drag.as_mut() {
                    drag.target = Some((placement.rect.left, placement.rect.top));
                    drag.after = Some(placement);
                }
                self.sync_window(hwnd, Some(placement))
            }
            Err(error) => {
                let placement = win32::window_placement(hwnd);
                let placement = placement.filter(|_| win32::is_current(drag.window));
                let _ = self.sync_window(hwnd, placement);
                self.drag = None;
                self.status = format!("移动失败: {error}");
                self.request_previews(Some(hwnd))
            }
        }
    }

    pub(super) fn drag_end(&mut self) -> Task<Message> {
        if let Some(drag) = self.drag.take() {
            if let (Some(before), Some(after)) = (drag.before, drag.after) {
                if before.changed(after) {
                    self.last_move = Some(before);
                }
            }
            if let Some((vx, vy)) = drag.target {
                self.status = format!("已移动到 ({vx}, {vy})");
                return self.request_previews(Some(drag.hwnd));
            }
        }
        Task::none()
    }
}
