use super::*;
use iced::advanced::{
    layout, mouse, overlay, renderer, widget::Tree, Clipboard, Layout, Overlay, Shell, Widget,
};
use iced::{keyboard, Event, Renderer, Theme, Vector};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Command {
    MoveToScreen(usize),
    Center,
    Action(WindowAction),
}

pub(super) const ACTIONS: [(&str, Command); 7] = [
    ("居中到当前屏幕", Command::Center),
    ("激活到前台", Command::Action(WindowAction::Activate)),
    ("最大化", Command::Action(WindowAction::Maximize)),
    ("最小化", Command::Action(WindowAction::Minimize)),
    ("还原", Command::Action(WindowAction::Restore)),
    (
        "置顶/取消置顶",
        Command::Action(WindowAction::ToggleTopmost),
    ),
    ("关闭", Command::Action(WindowAction::Close)),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum MenuItem {
    Screens,
    Command(Command),
}

pub(super) struct ListMenu {
    pub(super) state: context_menu::State<MenuItem, WindowTarget>,
    pub(super) generation: u64,
    // A reorder invalidates the open menu. Never resolve a command by index.
    opened_at: usize,
}

impl Default for ListMenu {
    fn default() -> Self {
        Self {
            state: context_menu::State::new([]),
            generation: 0,
            opened_at: 0,
        }
    }
}

impl ListMenu {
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
}

impl App {
    pub(super) fn route_input<'a>(&'a self, content: Element<'a, Message>) -> Element<'a, Message> {
        Element::new(InputLayer {
            content,
            menu: &self.menu,
            composing: self.composing,
            menu_invalidated: false,
        })
    }
}

// iced dispatches a whole batch to overlays before updating the base widgets.
// Route menu keys here so earlier scroll notifications precede the command.
struct InputLayer<'a> {
    content: Element<'a, Message>,
    menu: &'a ListMenu,
    composing: bool,
    menu_invalidated: bool,
}

impl Widget<Message, Theme, Renderer> for InputLayer<'_> {
    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.content
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        self.content.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn iced::advanced::widget::Operation,
    ) {
        self.content
            .as_widget_mut()
            .operate(&mut tree.children[0], layout, renderer, operation);
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(
            &tree.children[0],
            layout,
            cursor,
            viewport,
            renderer,
        )
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        // Subscription messages are delivered after widget dispatch. Track
        // changes here too, before the next key reaches a menu or TextInput.
        if let Some(active) = shortcuts::composition(event) {
            self.composing = active;
            // Even a subsequent Closed cannot revive the old generation.
            self.menu_invalidated |= active;
        }
        if matches!(event, Event::Window(iced::window::Event::Unfocused)) {
            self.menu_invalidated = true;
        }
        if let Event::Keyboard(keyboard::Event::KeyPressed {
            key,
            modifiers,
            repeat,
            ..
        }) = event
        {
            if self.menu.state.is_open() {
                if !self.menu_invalidated && !self.composing && !*repeat {
                    let press = iced_cube::keys::Event {
                        key: key.clone(),
                        modifiers: *modifiers,
                    };
                    let menu = &self.menu.state;
                    if let Some(event) = menu.target().and_then(|&target| {
                        menu.key_event(&context_menu::default_keymap(), &press, target)
                    }) {
                        shell.publish(Message::Menu(self.menu.generation, event));
                    }
                }
                shell.capture_event();
                return;
            }
            // TextInput normally drops focus on Escape. During preedit it
            // belongs to the candidate UI and must leave the editor intact.
            if self.composing && matches!(key, keyboard::Key::Named(keyboard::key::Named::Escape)) {
                shell.capture_event();
                return;
            }
        }
        self.content.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
    }

    fn overlay<'a>(
        &'a mut self,
        tree: &'a mut Tree,
        layout: Layout<'a>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'a, Message, Theme, Renderer>> {
        let panel = self.content.as_widget_mut().overlay(
            &mut tree.children[0],
            layout,
            renderer,
            viewport,
            translation,
        )?;
        if self.menu.state.is_open() {
            Some(overlay::Element::new(Box::new(RowPanel { panel })))
        } else {
            Some(panel)
        }
    }
}

struct RowPanel<'a> {
    panel: overlay::Element<'a, Message, Theme, Renderer>,
}

impl Overlay<Message, Theme, Renderer> for RowPanel<'_> {
    fn layout(&mut self, renderer: &Renderer, bounds: Size) -> layout::Node {
        self.panel.as_overlay_mut().layout(renderer, bounds)
    }

    fn draw(
        &self,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
    ) {
        self.panel
            .as_overlay()
            .draw(renderer, theme, style, layout, cursor);
    }

    fn mouse_interaction(
        &self,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        self.panel
            .as_overlay()
            .mouse_interaction(layout, cursor, renderer)
    }

    fn update(
        &mut self,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
    ) {
        if matches!(event, Event::Keyboard(keyboard::Event::KeyPressed { .. })) {
            return;
        }
        // Let an outside right press retarget a different card.
        if matches!(
            event,
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right))
        ) && self.mouse_interaction(layout, cursor, renderer) == mouse::Interaction::None
        {
            let mut outside = Vec::new();
            self.panel.as_overlay_mut().update(
                event,
                layout,
                cursor,
                renderer,
                clipboard,
                &mut Shell::new(&mut outside),
            );
            for message in outside {
                shell.publish(message);
            }
            return;
        }
        self.panel
            .as_overlay_mut()
            .update(event, layout, cursor, renderer, clipboard, shell);
    }

    fn overlay<'a>(
        &'a mut self,
        layout: Layout<'a>,
        renderer: &Renderer,
    ) -> Option<overlay::Element<'a, Message, Theme, Renderer>> {
        self.panel.as_overlay_mut().overlay(layout, renderer)
    }
}

impl App {
    fn menu_entries(&self) -> Vec<dropdown_menu::Entry<MenuItem>> {
        use dropdown_menu::{item, separator, submenu};
        let mut entries = Vec::new();
        if !self.screens.is_empty() {
            let screens = (0..self.screens.len()).map(|i| {
                item(
                    MenuItem::Command(Command::MoveToScreen(i)),
                    self.screen_label(i),
                )
            });
            entries.push(submenu(MenuItem::Screens, "移动到屏幕", screens));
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
        if self.view.mode() != ViewMode::List || generation != self.menu.generation {
            return Task::none();
        }
        match event {
            Event::Open(target, _) | Event::OpenFromKeyboard(target) => {
                let Some(index) = self.windows.iter().position(|win| {
                    win.target() == target && window_matches_query(win, &self.query)
                }) else {
                    self.menu.cancel();
                    self.status = "目标窗口已失效，请重新选择".into();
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

    pub(super) fn run_command(&mut self, target: WindowTarget, command: Command) -> Task<Message> {
        self.menu.cancel();
        if self.selected != Some(target.hwnd) {
            return Task::none();
        }
        let Some(win) = self
            .selected_window()
            .filter(|w| w.target() == target && target.is_current())
        else {
            self.selected = None;
            self.status = "目标窗口已失效，请刷新后重新选择".into();
            return Task::none();
        };
        let screen = match command {
            Command::Action(action) => return self.perform_action(target.hwnd, action),
            Command::MoveToScreen(index) => index,
            Command::Center => win.screen,
        };
        self.status = match move_window_to_screen(target.hwnd, screen, &self.screens) {
            Ok(_) => format!("已移动到屏幕 {}", screen + 1),
            Err(error) => format!("移动失败: {error}"),
        };
        Task::none()
    }
}
