use super::{App, Message};
use crate::i18n::errors;
use crate::layout::canvas_to_screen_with_origin;
use crate::model::ScreenTarget;
use crate::model::{Rect, WindowPlacement, WindowState, WindowTarget};
use crate::win32;
use iced::{Size, Task};
use std::time::Instant;

pub(super) struct CardClick {
    window: WindowTarget,
    position: (f32, f32),
    pressed: Instant,
}

#[derive(Clone)]
pub(super) struct Drag {
    pub(super) hwnd: usize,
    // Keep the offset in real pixels so rounding the drawn card cannot shift the window.
    pub(super) grab: (i32, i32),
    maximized_size: Option<(i32, i32)>,
    // Cursor position where the press started (canvas px).
    start: (f32, f32),
    pressed: Instant,
    pub(super) moved: bool,
    pub(super) list: bool,
    pub(super) minimized: bool,
    pub(super) list_hover: Option<usize>,
    pub(super) list_target: Option<ScreenTarget>,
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
    pub(super) fn card_released(&mut self, position: iced::Point) -> Task<Message> {
        let previous = self.last_click.take();
        let Some(drag) = self.drag.clone() else {
            return Task::none();
        };
        if self.control_pressed || self.composing {
            return self.drag_end();
        }
        let moved = drag.should_move(position.x, position.y);
        if !moved && drag.list && self.is_batch_selection() {
            let hwnd = drag.window.hwnd;
            if self.multi_select.selected.is_selected(hwnd) {
                self.select_window(hwnd, false);
            }
        }
        if moved {
            if drag.minimized {
                let target = drag.window;
                self.drag = None;
                return self.drop_minimized(target, position);
            }
            return self.drag_end();
        }
        let click = CardClick {
            window: drag.window,
            position: drag.start,
            pressed: drag.pressed,
        };
        self.drag = None;
        let scale = self.display_scale.max(1.);
        let double = previous.is_some_and(|first| {
            first.window == click.window
                && win32::double_click(
                    click.pressed.duration_since(first.pressed),
                    (click.position.0 - first.position.0) * scale,
                    (click.position.1 - first.position.1) * scale,
                )
        });
        if double {
            return self.activate_card(click.window);
        }
        self.last_click = Some(click);
        Task::none()
    }

    pub(super) fn list_drag_start(&mut self, hwnd: usize, x: f32, y: f32) {
        if self.view.mode() != super::ViewMode::List
            || self.menu.state.is_open()
            || self.drag.is_some()
        {
            return;
        }
        let Some(window) = self
            .windows
            .iter()
            .find(|w| w.hwnd == hwnd)
            .map(|win| win.target())
        else {
            return;
        };
        self.menu.cancel();
        if self.control_pressed {
            self.select_window(hwnd, true);
            return;
        }
        if self.is_batch_selection() && self.multi_select.selected.is_selected(hwnd) {
            self.template_menu.cancel();
            self.multi_select.preview = None;
            self.selected = Some(hwnd);
            self.status.clear();
        } else {
            self.select_window(hwnd, false);
        }
        self.drag = Some(Drag {
            hwnd,
            grab: (0, 0),
            maximized_size: None,
            start: (x, y),
            pressed: Instant::now(),
            moved: false,
            list: true,
            minimized: false,
            list_hover: None,
            list_target: None,
            target: None,
            window,
            before: None,
            after: None,
        });
    }

    pub(super) fn list_drag_move(&mut self, x: f32, y: f32) {
        if !self.drag.as_ref().is_some_and(|drag| drag.list) {
            return;
        }
        let moved = self.drag.as_ref().unwrap().should_move(x, y);
        self.drag.as_mut().unwrap().moved = moved;
        if !moved {
            return;
        }
        if self.screens.len() > 1 && self.list_drag_panel.is_none() {
            let area = self.list_area();
            let screens = self.screens.clone();
            self.list_drag_panel = Some(super::list_drag::layout(area, &screens));
        }
        let Some(panel) = self
            .list_drag_panel
            .as_ref()
            .filter(|panel| !panel.cards.is_empty())
        else {
            return;
        };
        let hover = super::list_drag::hit_screen(panel, iced::Point::new(x, y));
        let target = hover
            .and_then(|index| self.screens.get(index))
            .map(super::list_drag::target_from_screen);
        if let Some(drag) = self.drag.as_mut().filter(|drag| drag.list) {
            drag.list_hover = hover;
            drag.list_target = target;
        }
    }

    pub(super) fn list_drag_end(&mut self) {
        if self.list_drag_panel.is_some() || self.drag.as_ref().is_some_and(|drag| drag.list) {
            self.drag = None;
        }
        self.list_drag_panel = None;
    }

    pub(super) fn list_drop_target(&mut self, screen: crate::model::ScreenTarget) -> Task<Message> {
        let Some(drag) = self
            .drag
            .as_ref()
            .filter(|drag| drag.list && drag.moved)
            .cloned()
        else {
            return Task::none();
        };
        let valid = drag.list_target.is_some_and(|target| {
            target == screen
                && self
                    .screens
                    .iter()
                    .any(|s| super::list_drag::target_from_screen(s) == screen)
        });
        let legacy = drag.list_target.is_none()
            && self.screens.len() <= 1
            && self
                .screens
                .iter()
                .any(|s| super::list_drag::target_from_screen(s) == screen);
        self.drag = None;
        self.list_drag_panel = None;
        if !valid && !legacy {
            return Task::none();
        }
        let target = drag.window;
        if self.is_batch_selection() {
            if let Some(index) = self
                .screens
                .iter()
                .position(|s| super::list_drag::target_from_screen(s) == screen)
            {
                self.preview_batch_move(index);
            }
            return Task::none();
        }
        self.drag = None;
        self.run_command(target, super::commands::Command::MoveToScreen(screen))
    }

    pub(super) fn drag_start(&mut self, hwnd: usize, cx: f32, cy: f32, viewport: Size) {
        let Some(win) = self.windows.iter().find(|w| w.hwnd == hwnd) else {
            return;
        };
        let (window, screen, state, rect) = (win.target(), win.screen, win.state, win.rect);
        if screen >= self.screens.len() {
            return;
        }
        self.status.clear();
        let extended = self.control_pressed || self.shift_pressed;
        self.select_window(hwnd, extended);
        if extended {
            return;
        }
        self.layout_viewport = viewport;
        let (geo, _) = self.layout_geo();
        let (px, py) = geo.screen_point(screen, cx, cy);
        self.drag = Some(Drag {
            hwnd,
            grab: (px - rect.left, py - rect.top),
            maximized_size: (state == WindowState::Maximized)
                .then(|| (rect.width(), rect.height())),
            start: (cx, cy),
            pressed: Instant::now(),
            moved: false,
            list: false,
            minimized: state == WindowState::Minimized,
            list_hover: None,
            list_target: None,
            target: None,
            window,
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
                return Err(std::io::Error::other(errors::STALE));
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
        if drag.minimized {
            return Task::none();
        }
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
                self.status = self.failure("move_failed", &error);
                self.request_previews(Some(hwnd))
            }
        }
    }

    pub(super) fn drag_end(&mut self) -> Task<Message> {
        if let Some(drag) = self.drag.take() {
            if let (Some(before), Some(after)) = (drag.before, drag.after) {
                if before.changed(after) {
                    self.last_move = Some(super::UndoBatch::single(before));
                }
            }
            if let Some((vx, vy)) = drag.target {
                self.status = self
                    .tr("moved_to")
                    .replace("{x}", &vx.to_string())
                    .replace("{y}", &vy.to_string());
                return self.request_previews(Some(drag.hwnd));
            }
        }
        Task::none()
    }
}
