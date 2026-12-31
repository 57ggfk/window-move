use super::commands::{screen_at_cursor, Command, ACTIONS};
use super::{App, Message, ViewMode};
use crate::model::{WindowAction, WindowInfo, WindowTarget};
use crate::search::window_matches_query;
use crate::templates::LayoutTemplate;
use iced::{Element, Task};
use iced_cube::{context_menu, dropdown_menu};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum MenuItem {
    Screens,
    Templates,
    Template(LayoutTemplate),
    ArrangeMenu,
    Arrange(LayoutTemplate),
    Hide,
    HideSelected,
    MoreActions,
    IgnoreWindow,
    IgnoreApp,
    Command(Command),
}

pub(super) const SINGLE_TEMPLATES: [LayoutTemplate; 7] = [
    LayoutTemplate::LeftHalf,
    LayoutTemplate::RightHalf,
    LayoutTemplate::QuadrantTopLeft,
    LayoutTemplate::QuadrantTopRight,
    LayoutTemplate::QuadrantBottomLeft,
    LayoutTemplate::QuadrantBottomRight,
    LayoutTemplate::Center,
];

pub(super) const ARRANGE_TEMPLATES: [LayoutTemplate; 5] = [
    LayoutTemplate::Cascade,
    LayoutTemplate::Stack,
    LayoutTemplate::Tile,
    LayoutTemplate::TileHorizontal,
    LayoutTemplate::TileVertical,
];

#[derive(Clone, Copy)]
pub(super) enum LayoutScope {
    Window(WindowTarget),
    Selected,
}

impl LayoutScope {
    pub(super) fn groups(self) -> [(MenuItem, &'static str, &'static [LayoutTemplate]); 2] {
        let arrange = match self {
            Self::Window(_) => "arrange_current_screen",
            Self::Selected => "arrange_selected_windows",
        };
        [
            (MenuItem::Templates, "layout_templates", &SINGLE_TEMPLATES),
            (MenuItem::ArrangeMenu, arrange, &ARRANGE_TEMPLATES),
        ]
    }

    pub(super) fn message(self, template: LayoutTemplate) -> Message {
        match (self, template.is_arrangement()) {
            (Self::Window(target), false) => Message::Run(target, Command::Template(template)),
            (Self::Window(_), true) => Message::ArrangeCurrentPreview(template),
            (Self::Selected, false) => Message::BatchTemplatePreview(template),
            (Self::Selected, true) => Message::ArrangeSelectedPreview(template),
        }
    }
}

pub(super) struct WindowMenu {
    pub(super) state: context_menu::State<MenuItem, WindowTarget>,
    pub(super) generation: u64,
    // A reorder invalidates the open menu. Never resolve a command by index.
    opened_at: usize,
    // A selected peer can disappear or reuse its handle while the hit stays valid.
    selected: Vec<WindowTarget>,
}

impl Default for WindowMenu {
    fn default() -> Self {
        Self {
            state: context_menu::State::new([]),
            generation: 0,
            opened_at: 0,
            selected: Vec::new(),
        }
    }
}

impl WindowMenu {
    pub(super) fn cancel(&mut self) {
        self.generation += 1;
        self.state = context_menu::State::new([]);
        self.selected.clear();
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
    fn selected_targets(&self) -> impl Iterator<Item = WindowTarget> + '_ {
        self.windows
            .iter()
            .filter(|win| self.multi_select().is_selected(win.hwnd))
            .map(WindowInfo::target)
    }

    fn menu_entries(&self, scope: LayoutScope) -> Vec<dropdown_menu::Entry<MenuItem>> {
        use dropdown_menu::{item, separator, submenu};
        let batch = matches!(scope, LayoutScope::Selected);
        let cursor = crate::win32::cursor_position()
            .ok()
            .and_then(|point| screen_at_cursor(&self.screens, point));
        let mut entries = Vec::new();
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
            let screen_entries: Vec<dropdown_menu::Entry<MenuItem>> = screens.collect();
            entries.push(submenu(
                MenuItem::Screens,
                self.tr("move_to_screen"),
                screen_entries,
            ));
        }
        if !batch {
            for (label, command) in ACTIONS {
                let close = command == Command::Action(WindowAction::Close);
                if close {
                    entries.push(separator());
                }
                entries.push(item(MenuItem::Command(command), self.tr(label)).destructive(close));
            }
        }
        entries.push(separator());
        for (parent, label, templates) in scope.groups() {
            entries.push(submenu(
                parent,
                self.tr(label),
                templates.iter().map(|&template| {
                    let id = if template.is_arrangement() {
                        MenuItem::Arrange(template)
                    } else {
                        MenuItem::Template(template)
                    };
                    item(id, self.tr(template.label_key()))
                }),
            ));
        }
        if batch {
            entries.push(
                item(
                    MenuItem::HideSelected,
                    format!(
                        "{} ({})",
                        self.tr("hide_selected"),
                        self.multi_select().count()
                    ),
                )
                .destructive(true),
            );
        } else {
            entries.push(item(MenuItem::Hide, self.tr("hide")).destructive(true));
        }
        entries.push(separator());
        entries.push(submenu(
            MenuItem::MoreActions,
            self.tr("more_actions"),
            [
                item(MenuItem::IgnoreWindow, self.tr("ignore_window")),
                item(MenuItem::IgnoreApp, self.tr("ignore_app")),
            ],
        ));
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
                self.list_drag_end();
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
                let scope =
                    if self.is_batch_selection() && self.multi_select().is_selected(target.hwnd) {
                        LayoutScope::Selected
                    } else {
                        self.select_window(target.hwnd, false);
                        LayoutScope::Window(target)
                    };
                self.menu.opened_at = index;
                self.menu.selected = self.selected_targets().collect();
                self.status.clear();
                self.menu.generation += 1;
                self.menu.state = context_menu::State::new(self.menu_entries(scope));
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
                        self.status = self.tr("target_stale").into();
                    }
                    return Task::none();
                }
                let output = self.menu.state.update(event);
                if let Some(dropdown_menu::Output::Activated(
                    MenuItem::Template(template) | MenuItem::Arrange(template),
                )) = output
                {
                    if (!self.is_batch_selection() && self.selected != Some(target.hwnd))
                        || self.menu.selected.len() != self.multi_select().count()
                        || !self
                            .selected_targets()
                            .eq(self.menu.selected.iter().copied())
                    {
                        self.menu.cancel();
                        self.status = self.tr("target_stale").into();
                        return Task::none();
                    }
                    let scope = if self.is_batch_selection() {
                        LayoutScope::Selected
                    } else {
                        LayoutScope::Window(target)
                    };
                    return self.update(scope.message(template));
                }
                if let Some(dropdown_menu::Output::Activated(MenuItem::Hide)) = output {
                    return self.hide_selected();
                }
                if let Some(dropdown_menu::Output::Activated(MenuItem::HideSelected)) = output {
                    return self.hide_selected();
                }
                if let Some(dropdown_menu::Output::Activated(MenuItem::IgnoreWindow)) = output {
                    return self.ignore_target(target, false);
                }
                if let Some(dropdown_menu::Output::Activated(MenuItem::IgnoreApp)) = output {
                    return self.ignore_target(target, true);
                }
                if let Some(dropdown_menu::Output::Activated(MenuItem::Command(command))) = output {
                    if let Command::MoveToScreen(screen) = command {
                        if self.is_batch_selection() {
                            self.cancel_arrange();
                            if let Some(index) = screen.index_in(&self.screens) {
                                self.preview_batch_move(index);
                            } else {
                                self.menu.cancel();
                                self.status = self.tr("batch_screen_invalid").into();
                            }
                            return Task::none();
                        }
                    }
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
