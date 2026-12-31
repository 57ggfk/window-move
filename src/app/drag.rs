use super::{App, Message};
use crate::i18n::errors;
use crate::layout::canvas_to_screen_with_origin;
use crate::model::ScreenTarget;
use crate::model::{Rect, WindowInfo, WindowPlacement, WindowState, WindowTarget};
use crate::win32;
use iced::{Size, Task};
use std::sync::{Arc, Mutex};
use std::time::Instant;

#[derive(Clone, Copy)]
struct Sample {
    pointer: (i32, i32),
    input: Instant,
}

#[derive(Debug)]
enum Phase {
    Queued,
    Moving,
    Cancelled,
}

#[derive(Debug)]
pub(super) struct Flight {
    pub(super) window: WindowTarget,
    phase: Mutex<Phase>,
}

#[derive(Debug)]
pub(super) struct MoveResult {
    ticket: Arc<Flight>,
    input: Instant,
    result: std::io::Result<(win32::WindowPosition, WindowPlacement)>,
}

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
    pending: Option<Sample>,
    submitted: Option<(i32, i32)>,
    released: bool,
}

impl Drag {
    fn move_to(&self, pointer: (i32, i32), rect: Rect) -> (i32, i32) {
        let (gx, gy) = self.grab_in(rect);
        (pointer.0 - gx, pointer.1 - gy)
    }

    // Only project the canvas copy. The owner may constrain the requested
    // position or resize on a DPI transition, so readback always wins once idle.
    pub(super) fn project(
        &self,
        win: &mut WindowInfo,
        screens: &[crate::model::Screen],
        in_flight: bool,
    ) {
        let pointer = self
            .pending
            .map(|sample| sample.pointer)
            .or(self.submitted.filter(|_| in_flight));
        let Some(pointer) = pointer else { return };
        if win.state != WindowState::Normal || win.target() != self.window {
            return;
        }
        let (left, top) = self.move_to(pointer, win.rect);
        win.rect = Rect {
            left,
            top,
            right: left + win.rect.width(),
            bottom: top + win.rect.height(),
        };
        // No HMONITOR yet. Use the same largest-overlap fallback as readback.
        win.screen = WindowPlacement {
            rect: win.rect,
            monitor: 0,
            state: win.state,
            topmost: win.topmost,
        }
        .screen_index(screens);
    }

    fn apply(
        &self,
        sample: Sample,
        ticket: &Flight,
        trace: &crate::drag_trace::Trace,
    ) -> std::io::Result<(win32::WindowPosition, WindowPlacement)> {
        let check = || {
            if matches!(*ticket.phase.lock().unwrap(), Phase::Cancelled)
                || !win32::is_current(self.window)
            {
                return Err(std::io::Error::other(errors::STALE));
            }
            Ok(())
        };
        check()?;
        let before = match self.before {
            Some(before) => before,
            None => trace.measure("snapshot", || {
                win32::capture_position(self.window, &win32::enumerate_screens()?)
            })?,
        };
        // Never hold the ticket lock across a foreign window procedure.
        {
            let mut phase = ticket.phase.lock().unwrap();
            if matches!(*phase, Phase::Cancelled) {
                return Err(std::io::Error::other(errors::STALE));
            }
            *phase = Phase::Moving;
        }
        check()?;
        let placement = win32::move_window_traced(
            self.hwnd,
            &|rect| {
                check()?;
                Ok(self.move_to(sample.pointer, rect))
            },
            trace,
        )?;
        Ok((before, placement))
    }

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
        if drag.released {
            return Task::none();
        }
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
            if drag.list {
                return self.drag_end();
            }
            self.queue_drag(position, self.layout_viewport, Instant::now());
            return self.release_drag();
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
            self.arrange_preview = None;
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
            pending: None,
            submitted: None,
            released: false,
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
            self.list_drag_panel = Some(super::list_drag::layout(self.list_bounds, &self.screens));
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
            .map(crate::model::Screen::target);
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
        self.list_drag_end();
        let Some(index) = screen.index_in(&self.screens) else {
            return Task::none();
        };
        let direct = self.screens.len() == 1 && drag.list_target.is_none();
        if !direct && drag.list_target != Some(screen) {
            return Task::none();
        }
        if self.is_batch_selection() {
            self.preview_batch_move(index);
            return Task::none();
        }
        self.run_command(drag.window, super::commands::Command::MoveToScreen(screen))
    }

    pub(super) fn drag_start(&mut self, hwnd: usize, cx: f32, cy: f32, viewport: Size) {
        if self.drag.is_some() {
            return;
        }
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
        self.drag_trace = crate::drag_trace::Trace::from_env();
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
            pending: None,
            submitted: None,
            released: false,
            minimized: state == WindowState::Minimized,
            list_hover: None,
            list_target: None,
            target: None,
            window,
            before: None,
            after: None,
        });
    }

    pub(super) fn queue_drag(&mut self, point: iced::Point, viewport: Size, input: Instant) {
        let Some(drag) = self.drag.as_mut() else {
            return;
        };
        if drag.released || drag.list || !drag.should_move(point.x, point.y) {
            return;
        }
        // Latch the threshold even if this sample is in a monitor gap.
        drag.moved = true;
        if drag.minimized {
            return;
        }
        self.layout_viewport = viewport;
        let (geo, _) = self.layout_geo();
        if let Some((_, x, y)) = canvas_to_screen_with_origin(&geo, point.x, point.y) {
            let drag = self.drag.as_mut().unwrap();
            let pointer = (x, y);
            // Returning to the in-flight point also retracts a queued detour.
            drag.pending = (drag.submitted != Some(pointer)).then_some(Sample { pointer, input });
        }
    }

    pub(super) fn drag_frame(&self) -> Option<Instant> {
        if self.drag_flight.is_some() {
            return None;
        }
        self.drag.as_ref()?.pending.map(|sample| sample.input)
    }

    pub(super) fn release_drag(&mut self) -> Task<Message> {
        let Some(drag) = self.drag.as_mut() else {
            return Task::none();
        };
        if drag.list || drag.minimized {
            return self.drag_end();
        }
        drag.released = true;
        self.drag_trace.release();
        self.submit_drag()
    }

    pub(super) fn submit_drag(&mut self) -> Task<Message> {
        if self.drag_flight.is_some() {
            return Task::none();
        }
        let Some(drag) = self.drag.as_mut() else {
            return Task::none();
        };
        let Some(sample) = drag.pending.take() else {
            return if drag.released {
                self.drag_end()
            } else {
                Task::none()
            };
        };
        let window = drag.window;
        if !self.windows.iter().any(|win| win.target() == window) {
            self.drag = None;
            return Task::none();
        }
        if !win32::is_current(window) {
            return self.drag_failed(window, &std::io::Error::other(errors::STALE));
        }
        drag.submitted = Some(sample.pointer);
        let drag = drag.clone();
        let trace = self.drag_trace.clone();
        let ticket = Arc::new(Flight {
            window,
            phase: Mutex::new(Phase::Queued),
        });
        self.drag_flight = Some(ticket.clone());
        Task::future(async move {
            let result = drag.apply(sample, &ticket, &trace);
            Message::DragMoved(Arc::new(MoveResult {
                ticket,
                input: sample.input,
                result,
            }))
        })
    }

    pub(super) fn drag_moved(&mut self, reply: &MoveResult) -> Task<Message> {
        if !self
            .drag_flight
            .as_ref()
            .is_some_and(|current| Arc::ptr_eq(current, &reply.ticket))
        {
            return Task::none();
        }
        self.drag_flight = None;
        if matches!(*reply.ticket.phase.lock().unwrap(), Phase::Cancelled) {
            // A newer gesture may already have released while this call drained.
            return if self.drag.as_ref().is_some_and(|d| d.released) {
                self.submit_drag()
            } else {
                Task::none()
            };
        }
        let window = reply.ticket.window;
        let Some(drag) = self.drag.as_mut().filter(|drag| drag.window == window) else {
            return Task::none();
        };
        if !self.windows.iter().any(|win| win.target() == window) {
            self.drag = None;
            return Task::none();
        }
        if !win32::is_current(window) {
            return self.drag_failed(window, &std::io::Error::other(errors::STALE));
        }
        match &reply.result {
            Ok((before, placement)) => {
                drag.before = Some(*before);
                self.apply_drag_placement(reply.input, *placement)
            }
            Err(error) => self.drag_failed(window, error),
        }
    }

    fn apply_drag_placement(
        &mut self,
        input: Instant,
        placement: WindowPlacement,
    ) -> Task<Message> {
        let drag = self.drag.as_mut().unwrap();
        drag.target = Some((placement.rect.left, placement.rect.top));
        drag.after = Some(placement);
        let (hwnd, released) = (drag.hwnd, drag.released);
        self.drag_trace.applied(input);
        let sync = self.sync_window(hwnd, Some(placement));
        if released {
            Task::batch([sync, self.submit_drag()])
        } else {
            sync
        }
    }

    fn drag_failed(&mut self, window: WindowTarget, error: &std::io::Error) -> Task<Message> {
        let placement = win32::window_placement(window.hwnd).filter(|_| win32::is_current(window));
        let _ = self.sync_window(window.hwnd, placement);
        self.drag = None;
        self.status = self.failure("move_failed", error);
        self.request_previews(Some(window.hwnd))
    }

    #[cfg(test)]
    pub(super) fn drag_move(
        &mut self,
        x: f32,
        y: f32,
        viewport: Size,
        move_to: impl FnOnce(usize, &dyn Fn(Rect) -> (i32, i32)) -> std::io::Result<WindowPlacement>,
    ) -> Task<Message> {
        self.queue_drag(iced::Point::new(x, y), viewport, Instant::now());
        let Some(drag) = self.drag.as_mut() else {
            return Task::none();
        };
        let Some(sample) = drag.pending.take() else {
            return Task::none();
        };
        drag.submitted = Some(sample.pointer);
        let window = drag.window;
        match move_to(drag.hwnd, &|rect| drag.move_to(sample.pointer, rect)) {
            Ok(placement) => self.apply_drag_placement(sample.input, placement),
            Err(error) => self.drag_failed(window, &error),
        }
    }

    pub(super) fn drag_end(&mut self) -> Task<Message> {
        // Losing focus drops unsent motion. Once restore/position has started,
        // its real placement still owns the gesture's undo and final preview.
        if !self.hidden() {
            if let (Some(drag), Some(ticket)) = (&mut self.drag, &self.drag_flight) {
                let mut phase = ticket.phase.lock().unwrap();
                if matches!(*phase, Phase::Moving) {
                    drag.pending = None;
                    drag.released = true;
                    return Task::none();
                }
                *phase = Phase::Cancelled;
            }
        }
        match self.finish_drag() {
            Some(hwnd) => {
                let work = self.request_previews(Some(hwnd));
                self.drag_trace.wait_for(hwnd, self.previews.generation);
                work
            }
            None => Task::none(),
        }
    }

    pub(super) fn cancel_drag(&mut self) -> Option<Drag> {
        if let Some(ticket) = &self.drag_flight {
            *ticket.phase.lock().unwrap() = Phase::Cancelled;
        }
        self.drag.take()
    }

    // A full refresh owns the next request. Dropping a scheduled task would
    // leave a ticket that falsely satisfies subsequent cache lookups.
    pub(super) fn finish_drag(&mut self) -> Option<usize> {
        self.list_drag_panel = None;
        if let Some(drag) = self.cancel_drag() {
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
                return Some(drag.hwnd);
            }
        }
        None
    }
}
