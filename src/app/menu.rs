use super::commands::{screen_at_cursor, Command, ACTIONS};
use super::{App, Message, ViewMode};
use crate::model::{WindowAction, WindowInfo, WindowTarget};
use crate::search::window_matches_query;
use iced::{Element, Task};
use iced_cube::{context_menu, dropdown_menu};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum MenuItem {
    Screens,
    Command(Command),
}

pub(super) struct WindowMenu {
    pub(super) state: context_menu::State<MenuItem, WindowTarget>,
    pub(super) generation: u64,
    // A reorder invalidates the open menu. Never resolve a command by index.
    opened_at: usize,
}

impl Default for WindowMenu {
    fn default() -> Self {
        Self {
            state: context_menu::State::new([]),
            generation: 0,
            opened_at: 0,
        }
    }
}

impl WindowMenu {
    pub(super) fn cancel(&mut self) {
        self.generation += 1;
        self.state = context_menu::State::new([]);
    }

    pub(super) fn row<'a>(
        &'a self,
        target: WindowTarget,
        card: Element<'a, Message>,
    ) -> Element<'a, Message> {
        let generation = self.generation;
        context_menu::keyed(&self.state, target, card)
            .width(240.0)
            .on_event(move |event| Message::Menu(generation, event))
            .into()
    }

    pub(super) fn canvas<'a>(&'a self, content: Element<'a, Message>) -> Element<'a, Message> {
        let Some(&target) = self.state.target() else {
            return content;
        };
        let generation = self.generation;
        context_menu::keyed(&self.state, target, content)
            .width(240.0)
            .on_event(move |event| {
                let event = match event {
                    context_menu::Event::Menu(event) => event,
                    _ => dropdown_menu::Event::Close,
                };
                Message::Menu(generation, context_menu::Event::Menu(event))
            })
            .into()
    }
}

impl App {
    fn menu_entries(&self) -> Vec<dropdown_menu::Entry<MenuItem>> {
        use dropdown_menu::{item, separator, submenu};
        let mut entries = Vec::new();
        let cursor = crate::win32::cursor_position()
            .ok()
            .and_then(|point| screen_at_cursor(&self.screens, point));
        if !self.screens.is_empty() {
            let screens = self.screens.iter().enumerate().map(|(index, screen)| {
                let label = self.screen_label(index);
                let label = if cursor.is_some_and(|(current, _)| current == index) {
                    format!("{label}{}", self.tr("cursor_screen"))
                } else {
                    label
                };
                item(
                    MenuItem::Command(Command::MoveToScreen(screen.target())),
                    label,
                )
            });
            entries.push(submenu(
                MenuItem::Screens,
                self.tr("move_to_screen"),
                screens,
            ));
        }
        for (label, command) in ACTIONS {
            let close = command == Command::Action(WindowAction::Close);
            if close {
                entries.push(separator());
            }
            entries.push(item(MenuItem::Command(command), label).destructive(close));
        }
        entries
    }

    pub(super) fn menu_event(
        &mut self,
        generation: u64,
        event: context_menu::Event<MenuItem, WindowTarget>,
    ) -> Task<Message> {
        use context_menu::Event;
        if generation != self.menu.generation {
            return Task::none();
        }
        match event {
            Event::Open(target, _) | Event::OpenFromKeyboard(target) => {
                let layout = self.view.mode() == ViewMode::Layout;
                if layout
                    && (self.drag.is_some()
                        || self.composing
                        || matches!(event, Event::OpenFromKeyboard(_)))
                {
                    return Task::none();
                }
                let Some(index) = self.windows.iter().position(|win| {
                    win.target() == target && (layout || window_matches_query(win, &self.query))
                }) else {
                    self.menu.cancel();
                    self.status = self.tr("target_stale").into();
                    return Task::none();
                };
                self.selected = Some(target.hwnd);
                self.menu.opened_at = index;
                self.status.clear();
                self.menu.generation += 1;
                self.menu.state = context_menu::State::new(self.menu_entries());
                self.menu.state.update(event);
            }
            Event::Menu(_) => {
                let Some(&target) = self.menu.state.target() else {
                    return Task::none();
                };
                if self
                    .windows
                    .get(self.menu.opened_at)
                    .map(WindowInfo::target)
                    != Some(target)
                {
                    self.menu.cancel();
                    if self.selected_window().map(WindowInfo::target) != Some(target) {
                        self.selected = None;
                        self.status = "目标窗口已失效，请刷新后重新选择".into();
                    }
                    return Task::none();
                }
                let output = self.menu.state.update(event);
                if let Some(dropdown_menu::Output::Activated(MenuItem::Command(command))) = output {
                    return self.run_command(target, command);
                }
                if !self.menu.state.is_open() {
                    // A single outside right press can emit Close(A), Open(B)
                    // in the same frame. Open advances the generation.
                    self.menu.state = context_menu::State::new([]);
                }
            }
        }
        Task::none()
    }
}
