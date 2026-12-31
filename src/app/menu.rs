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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TemplateMenuItem {
    Single(usize),
    Arrange(usize),
}

pub(super) struct TemplateMenu {
    pub(super) target: Option<WindowTarget>,
    pub(super) state: dropdown_menu::State<TemplateMenuItem>,
    pub(super) generation: u64,
}

impl Default for TemplateMenu {
    fn default() -> Self {
        Self {
            state: dropdown_menu::State::new([]),
            target: None,
            generation: 0,
        }
    }
}

impl TemplateMenu {
    pub(super) fn entries(app: &App) -> Vec<dropdown_menu::Entry<TemplateMenuItem>> {
        use dropdown_menu::{item, separator, submenu};
        let target_screen = app.selected_window().map(|win| win.screen);
        let title = target_screen.map_or_else(
            || app.tr("layout_templates").to_string(),
            |index| {
                app.tr("template_screen")
                    .replace("{screen}", &(index + 1).to_string())
            },
        );
        let mut entries = vec![dropdown_menu::group_label(title)];
        for (index, template) in SINGLE_TEMPLATES.iter().enumerate() {
            entries.push(item(
                TemplateMenuItem::Single(index),
                app.tr(template.label_key()),
            ));
        }
        entries.push(separator());
        entries.push(submenu(
            TemplateMenuItem::Single(7),
            app.tr("arrange_current_screen"),
            ARRANGE_TEMPLATES
                .iter()
                .enumerate()
                .map(|(index, template)| {
                    item(
                        TemplateMenuItem::Arrange(index),
                        app.tr(template.label_key()),
                    )
                }),
        ));
        entries
    }

    pub(super) fn cancel(&mut self) {
        self.generation += 1;
        self.state = dropdown_menu::State::new([]);
        self.target = None;
    }

    pub(super) fn open(
        &mut self,
        target: WindowTarget,
        entries: Vec<dropdown_menu::Entry<TemplateMenuItem>>,
    ) {
        self.generation += 1;
        self.target = Some(target);
        self.state = dropdown_menu::State::new(entries);
        let _ = self.state.update(dropdown_menu::Event::Toggle);
    }

    pub(super) fn on_event(
        &mut self,
        event: dropdown_menu::Event<TemplateMenuItem>,
    ) -> Option<LayoutTemplate> {
        match self.state.update(event) {
            Some(dropdown_menu::Output::Activated(TemplateMenuItem::Single(index))) => {
                SINGLE_TEMPLATES.get(index).copied()
            }
            Some(dropdown_menu::Output::Activated(TemplateMenuItem::Arrange(index))) => {
                ARRANGE_TEMPLATES.get(index).copied()
            }
            _ => None,
        }
    }

    pub(super) fn view<'a>(
        &'a self,
        trigger: impl Into<Element<'a, Message>>,
    ) -> Element<'a, Message> {
        dropdown_menu::dropdown_menu(&self.state, trigger)
            .on_event(move |event| Message::TemplateMenu(self.generation, event))
            .into()
    }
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
    fn menu_entries(&self, batch: bool) -> Vec<dropdown_menu::Entry<MenuItem>> {
        use dropdown_menu::{item, separator, submenu};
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
        let scope = if batch {
            "arrange_selected_windows"
        } else {
            "arrange_current_screen"
        };
        entries.push(submenu(
            MenuItem::ArrangeMenu,
            self.tr(scope),
            ARRANGE_TEMPLATES
                .into_iter()
                .map(|template| item(MenuItem::Arrange(template), self.tr(template.label_key()))),
        ));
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
                let batch = self.is_batch_selection()
                    && self.multi_select.selected.is_selected(target.hwnd);
                if !batch {
                    self.select_window(target.hwnd, false);
                }
                self.menu.opened_at = index;
                self.status.clear();
                self.menu.generation += 1;
                self.menu.state = context_menu::State::new(self.menu_entries(batch));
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
                if let Some(dropdown_menu::Output::Activated(MenuItem::Arrange(template))) = output
                {
                    if self.is_batch_selection()
                        && self.multi_select.selected.is_selected(target.hwnd)
                    {
                        self.preview_arrange_selected(template);
                    } else if !self.is_batch_selection() && self.selected == Some(target.hwnd) {
                        self.preview_arrange_current(template);
                    } else {
                        self.menu.cancel();
                        self.status = self.tr("target_stale").into();
                    }
                    return Task::none();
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
