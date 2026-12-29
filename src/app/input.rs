use super::{
    shortcuts::{self, Shortcut},
    App, Message, ViewMode,
};
use iced::advanced::{
    layout, mouse, overlay, renderer,
    widget::{
        operation::focusable::{self, Focusable},
        Id, Operation, Tree,
    },
    Clipboard, Layout, Overlay, Shell, Widget,
};
use iced::{keyboard, Event, Point, Renderer, Theme, Vector};
use iced::{Element, Length, Rectangle, Size};
use iced_cube::{context_menu, dropdown_menu};

impl App {
    pub(super) fn route_input<'a>(&'a self, content: Element<'a, Message>) -> Element<'a, Message> {
        Element::new(InputLayer {
            content,
            app: self,
            blurred: self.blurred,
            composing: self.composing,
            menu_invalidated: false,
        })
    }
}

// iced dispatches a whole batch to overlays before updating the base widgets.
// Route menu keys here so earlier scroll notifications precede the command.
struct InputLayer<'a> {
    content: Element<'a, Message>,
    app: &'a App,
    blurred: bool,
    composing: bool,
    menu_invalidated: bool,
}

#[derive(Default)]
enum EditorFocus {
    #[default]
    None,
    Search,
    Settings,
}

impl Operation for EditorFocus {
    fn focusable(&mut self, id: Option<&Id>, _: Rectangle, state: &mut dyn Focusable) {
        if state.is_focused() {
            *self = if id == Some(&Id::new(shortcuts::SEARCH)) {
                Self::Search
            } else {
                Self::Settings
            };
        }
    }

    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }
}

impl InputLayer<'_> {
    fn menu_open(&self) -> bool {
        self.app.menu.state.is_open() || self.app.template_menu.state.is_open()
    }

    fn can_focus_search(&self) -> bool {
        self.app.drag.is_none() && self.app.multi_select.preview.is_none()
    }

    fn can_focus_results(&self) -> bool {
        self.can_focus_search()
            && self.app.view.mode() == ViewMode::List
            && self
                .app
                .windows
                .iter()
                .any(|win| crate::search::window_matches_query(win, &self.app.query))
    }

    fn menu_key(&self, press: &iced_cube::keys::Event) -> Option<Message> {
        let menu = &self.app.menu;
        if let Some(&target) = menu.state.target() {
            return menu
                .state
                .key_event(&context_menu::default_keymap(), press, target)
                .map(|event| Message::Menu(menu.generation, event));
        }
        let templates = &self.app.template_menu;
        templates
            .state
            .key_event(&dropdown_menu::default_keymap(), press)
            .map(|event| Message::TemplateMenu(templates.generation, event))
    }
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
        // Publish state changes before the next widget message, including a
        // mouse press in this same iced batch. A subscription would run later.
        match event {
            Event::Keyboard(keyboard::Event::ModifiersChanged(modifiers)) => {
                shell.publish(Message::ControlPressed(modifiers.control()));
            }
            Event::Window(iced::window::Event::Unfocused) => {
                self.blurred = true;
                self.composing = false;
                self.menu_invalidated = true;
                shell.publish(Message::Blur);
            }
            Event::Window(iced::window::Event::Focused) => {
                self.blurred = false;
                if !self.menu_open() {
                    self.menu_invalidated = false;
                }
                shell.publish(Message::Focus);
            }
            _ => {}
        }
        if let Some(active) = shortcuts::composition(event) {
            self.composing = active;
            self.menu_invalidated |= active;
            shell.publish(Message::Composing(active));
        }
        if self.menu_open()
            && self.app.view.mode() == ViewMode::Layout
            && matches!(
                event,
                Event::Window(iced::window::Event::Resized(_) | iced::window::Event::Rescaled(_))
            )
        {
            self.menu_invalidated = true;
        }
        let mut command = None;
        if let Event::Keyboard(keyboard::Event::KeyPressed {
            key,
            modifiers,
            repeat,
            ..
        }) = event
        {
            if self.menu_open() {
                if !self.menu_invalidated && !self.blurred && !self.composing && !*repeat {
                    let press = iced_cube::keys::Event {
                        key: key.clone(),
                        modifiers: *modifiers,
                    };
                    if let Some(message) = self.menu_key(&press) {
                        shell.publish(message);
                    }
                }
                shell.capture_event();
                return;
            }
            command = shortcuts::shortcut(key, *modifiers, *repeat, false);
            let enter = matches!(key, keyboard::Key::Named(keyboard::key::Named::Enter));
            let escape = matches!(key, keyboard::Key::Named(keyboard::key::Named::Escape));
            if self.blurred
                || ((enter || escape) && *repeat)
                || ((command.is_some() || enter || escape)
                    && (self.composing || self.menu_invalidated))
            {
                shell.capture_event();
                return;
            }
            if command == Some(Shortcut::Find) {
                // Focus synchronously so the next character in this batch is
                // delivered to the search editor, not the previous control.
                if self.can_focus_search() {
                    self.operate(
                        tree,
                        layout,
                        renderer,
                        &mut focusable::focus(shortcuts::SEARCH.into()),
                    );
                    shell.request_redraw();
                }
                shell.capture_event();
                return;
            }
            if command.is_some() {
                let mut editor = EditorFocus::default();
                self.operate(tree, layout, renderer, &mut editor);
                if !matches!(editor, EditorFocus::None)
                    && matches!(command, Some(Shortcut::UndoMove | Shortcut::MoveToCursor))
                {
                    shell.capture_event();
                    return;
                }
                if matches!(editor, EditorFocus::Settings) {
                    command = None;
                } else if matches!(editor, EditorFocus::Search)
                    && matches!(command, Some(Shortcut::Next | Shortcut::Previous))
                    && self.can_focus_results()
                {
                    self.operate(tree, layout, renderer, &mut focusable::unfocus());
                }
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
        if let Some(key) = command {
            if !shell.is_event_captured() || key == Shortcut::Escape {
                shell.publish(Message::Shortcut(key));
                shell.capture_event();
            }
        }
    }

    fn overlay<'a>(
        &'a mut self,
        tree: &'a mut Tree,
        layout: Layout<'a>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'a, Message, Theme, Renderer>> {
        let menu_open = self.menu_open();
        let panel = self.content.as_widget_mut().overlay(
            &mut tree.children[0],
            layout,
            renderer,
            viewport,
            translation,
        )?;
        if menu_open {
            Some(overlay::Element::new(Box::new(MenuPanel {
                panel,
                layout: self.app.view.mode() == ViewMode::Layout,
                template_generation: self
                    .app
                    .template_menu
                    .state
                    .is_open()
                    .then_some(self.app.template_menu.generation),
                invalidated: self.composing || self.menu_invalidated,
            })))
        } else if self.app.drag.as_ref().is_some_and(|drag| drag.list) {
            Some(overlay::Element::new(Box::new(ListDragLayer {
                panel,
                cursor: None,
            })))
        } else {
            Some(panel)
        }
    }
}

struct ListDragLayer<'a> {
    panel: overlay::Element<'a, Message, Theme, Renderer>,
    cursor: Option<Point>,
}

impl Overlay<Message, Theme, Renderer> for ListDragLayer<'_> {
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
        match event {
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                if let Some(position) = cursor.position() {
                    let local = Point::new(
                        position.x - layout.bounds().x,
                        position.y - layout.bounds().y,
                    );
                    if self.cursor != Some(local) {
                        self.cursor = Some(local);
                        shell.publish(Message::ListDragMove(local.x, local.y));
                    }
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                shell.publish(Message::ListDragEnd);
                shell.capture_event();
                return;
            }
            Event::Keyboard(keyboard::Event::KeyPressed {
                key: keyboard::Key::Named(keyboard::key::Named::Escape),
                repeat: false,
                ..
            }) => {
                shell.publish(Message::ListDragEnd);
                shell.capture_event();
                return;
            }
            _ => {}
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

struct MenuPanel<'a> {
    panel: overlay::Element<'a, Message, Theme, Renderer>,
    layout: bool,
    invalidated: bool,
    template_generation: Option<u64>,
}

impl Overlay<Message, Theme, Renderer> for MenuPanel<'_> {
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
        if let (Some(generation), Event::Mouse(mouse::Event::WheelScrolled { .. })) =
            (self.template_generation, event)
        {
            shell.publish(Message::TemplateMenu(
                generation,
                dropdown_menu::Event::Close,
            ));
            return;
        }
        if self.layout {
            self.invalidated |= shortcuts::composition(event) == Some(true)
                || matches!(
                    event,
                    Event::Window(
                        iced::window::Event::Unfocused
                            | iced::window::Event::Resized(_)
                            | iced::window::Event::Rescaled(_)
                    )
                );
            if self.invalidated && matches!(event, Event::Mouse(_)) {
                shell.capture_event();
                return;
            }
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
