use super::{App, Command, Message, ViewMode};
use crate::model::{WindowAction, WindowInfo, WindowTarget};
use crate::search::window_matches_query;
use iced::advanced::{
    input_method,
    widget::{
        self,
        operation::{self, Outcome, Scrollable},
        Id, Operation,
    },
};
use iced::keyboard::{self, key::Named, Key, Modifiers};
use iced::{event::Status, Event, Vector};
use iced::{Rectangle, Task};

pub(super) const SEARCH: &str = "window-search";
pub(super) const LIST: &str = "window-results";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Shortcut {
    Find,
    Previous,
    Next,
    Activate,
    Escape,
    MoveToCursor,
    UndoMove,
}

pub(super) fn shortcut(
    key: &Key,
    modifiers: Modifiers,
    repeat: bool,
    captured: bool,
) -> Option<Shortcut> {
    if repeat {
        return None;
    }
    // TextInput captures Escape when it releases focus. It also captures
    // Enter via on_submit, which must never activate a window while typing.
    match (key.as_ref(), modifiers) {
        (Key::Named(Named::Escape), m) if m.is_empty() => Some(Shortcut::Escape),
        _ if captured => None,
        (Key::Character(c), Modifiers::CTRL) if c.eq_ignore_ascii_case("f") => Some(Shortcut::Find),
        (Key::Character(c), Modifiers::CTRL) if c.eq_ignore_ascii_case("z") => {
            Some(Shortcut::UndoMove)
        }
        (Key::Character(c), m)
            if m == Modifiers::CTRL | Modifiers::SHIFT && c.eq_ignore_ascii_case("m") =>
        {
            Some(Shortcut::MoveToCursor)
        }
        (_, m) if !m.is_empty() => None,
        (Key::Named(Named::ArrowUp), _) => Some(Shortcut::Previous),
        (Key::Named(Named::ArrowDown), _) => Some(Shortcut::Next),
        (Key::Named(Named::Enter), _) => Some(Shortcut::Activate),
        _ => None,
    }
}

pub(super) fn subscription(menu_open: bool) -> iced::Subscription<Message> {
    // Escape also reaches us after the menu closes. Use the menu state
    // from dispatch, while still forwarding focus and input method events.
    iced::event::listen_with(listen)
        .with(menu_open)
        .filter_map(|(open, message)| match message {
            Message::Shortcut(_) if open => None,
            _ => Some(message),
        })
}

// Empty preedit and commit can both arrive before the candidate UI closes.
pub(super) fn composition(event: &Event) -> Option<bool> {
    match event {
        Event::InputMethod(input_method::Event::Opened | input_method::Event::Preedit(..)) => {
            Some(true)
        }
        Event::InputMethod(input_method::Event::Closed) => Some(false),
        _ => None,
    }
}

pub(super) fn listen(event: Event, status: Status, _: iced::window::Id) -> Option<Message> {
    match event {
        Event::Keyboard(keyboard::Event::ModifiersChanged(modifiers)) => {
            Some(Message::ControlPressed(modifiers.control()))
        }
        Event::Keyboard(keyboard::Event::KeyPressed {
            key,
            modifiers,
            repeat,
            ..
        }) => shortcut(&key, modifiers, repeat, status == Status::Captured).map(Message::Shortcut),
        Event::Window(iced::window::Event::Unfocused) => Some(Message::Blur),
        _ => composition(&event).map(Message::Composing),
    }
}

impl App {
    pub(super) fn handle_shortcut(&mut self, key: Shortcut, focused: bool) -> Task<Message> {
        if !focused
            || self.composing
            || self.drag.is_some()
            || self.menu.state.is_open()
            || (self.multi_select.preview.is_some() && key != Shortcut::Escape)
        {
            return Task::none();
        }

        match key {
            Shortcut::UndoMove => self.undo_move(),
            Shortcut::MoveToCursor => {
                let target = match self.view.mode() {
                    ViewMode::List => self.visible_target(),
                    ViewMode::Layout => self.selected_window().map(WindowInfo::target),
                };
                target.map_or_else(Task::none, |target| {
                    self.run_command(target, Command::MoveToCursor)
                })
            }
            Shortcut::Find => iced::widget::operation::focus(SEARCH),
            Shortcut::Escape => {
                if self.multi_select.preview.is_some() {
                    self.cancel_batch();
                    return Task::none();
                }
                self.query.clear();
                Task::none()
            }
            Shortcut::Next | Shortcut::Previous if self.view.mode() == ViewMode::List => {
                self.navigate(key == Shortcut::Next)
            }
            Shortcut::Activate => {
                let Some(target) = self.visible_target() else {
                    return Task::none();
                };
                self.run_command(target, Command::Action(WindowAction::Activate))
            }
            _ => Task::none(),
        }
    }

    pub(super) fn visible_target(&self) -> Option<WindowTarget> {
        self.selected_window()
            .filter(|win| window_matches_query(win, &self.query))
            .map(WindowInfo::target)
    }

    pub(super) fn navigate(&mut self, down: bool) -> Task<Message> {
        let rows: Vec<_> = self
            .window_groups()
            .into_iter()
            .flat_map(|(_, windows)| windows)
            .map(|win| win.hwnd)
            .collect();
        if rows.is_empty() {
            return Task::none();
        }
        let last = rows.len() - 1;
        let index = match (
            rows.iter().position(|&hwnd| Some(hwnd) == self.selected),
            down,
        ) {
            (None, true) => 0,
            (None, false) => last,
            (Some(i), true) => (i + 1).min(last),
            (Some(i), false) => i.saturating_sub(1),
        };
        self.selected = Some(rows[index]);
        self.status.clear();
        Task::batch([
            widget::operate(operation::focusable::unfocus()),
            widget::operate(Reveal::new(rows[index])),
        ])
    }
}

pub(super) fn row_id(hwnd: usize) -> Id {
    Id::from(format!("window-row-{hwnd}"))
}

// Measure the actual card after layout. Titles can wrap and group headers
// and thumbnail sizes vary, so the row index alone cannot give a pixel offset.
pub(super) struct Reveal {
    target: Id,
    viewport: Option<(Rectangle, f32)>,
    offset: Option<f32>,
}

impl Reveal {
    #[cfg(test)]
    pub(super) fn is_visible(&self) -> bool {
        self.viewport
            .is_some_and(|(_, current)| Some(current) == self.offset)
    }

    pub(super) fn new(hwnd: usize) -> Self {
        Self {
            target: row_id(hwnd),
            viewport: None,
            offset: None,
        }
    }
}

pub(super) fn reveal_offset(top: f32, height: f32, current: f32, viewport: f32) -> f32 {
    current.clamp((top + height - viewport).min(top), top)
}

impl<T: Send + 'static> Operation<T> for Reveal {
    fn traverse(&mut self, visit: &mut dyn FnMut(&mut dyn Operation<T>)) {
        visit(self);
    }

    fn scrollable(
        &mut self,
        id: Option<&Id>,
        bounds: Rectangle,
        _: Rectangle,
        translation: Vector,
        _: &mut dyn Scrollable,
    ) {
        if id == Some(&Id::new(LIST)) {
            self.viewport = Some((bounds, translation.y));
        }
    }

    fn container(&mut self, id: Option<&Id>, row: Rectangle) {
        if id == Some(&self.target) {
            if let Some((bounds, current)) = self.viewport {
                self.offset = Some(reveal_offset(
                    row.y - bounds.y,
                    row.height,
                    current,
                    bounds.height,
                ));
            }
        }
    }

    fn finish(&self) -> Outcome<T> {
        let Some(y) = self.offset else {
            return Outcome::None;
        };
        Outcome::Chain(Box::new(operation::scrollable::scroll_to(
            Id::new(LIST),
            operation::scrollable::AbsoluteOffset {
                x: None,
                y: Some(y),
            },
        )))
    }
}
