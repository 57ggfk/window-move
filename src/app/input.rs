use super::{shortcuts, App, Message, ViewMode, WindowMenu};
use iced::advanced::{
    layout, mouse, overlay, renderer,
    widget::{operation::focusable::Focusable, Id, Operation, Tree},
    Clipboard, Layout, Overlay, Shell, Widget,
};
use iced::{keyboard, Event, Point, Renderer, Theme, Vector};
use iced::{Element, Length, Rectangle, Size};
use iced_cube::context_menu;

impl App {
    pub(super) fn route_input<'a>(&'a self, content: Element<'a, Message>) -> Element<'a, Message> {
        Element::new(InputLayer {
            content,
            menu: &self.menu,
            template_open: self.template_menu.state.is_open(),
            composing: self.composing,
            menu_invalidated: false,
            layout: self.view.mode() == ViewMode::Layout,
            list_drag: self.drag.as_ref().is_some_and(|drag| drag.list),
        })
    }
}

// iced dispatches a whole batch to overlays before updating the base widgets.
// Route menu keys here so earlier scroll notifications precede the command.
struct InputLayer<'a> {
    content: Element<'a, Message>,
    menu: &'a WindowMenu,
    template_open: bool,
    composing: bool,
    menu_invalidated: bool,
    layout: bool,
    list_drag: bool,
}

#[derive(Default)]
struct SearchFocus(bool);

impl Operation for SearchFocus {
    fn focusable(&mut self, id: Option<&Id>, _: Rectangle, state: &mut dyn Focusable) {
        if id == Some(&Id::new(shortcuts::SEARCH)) {
            self.0 = state.is_focused();
        }
    }

    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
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
        // tiny-skia 0.14.1 paints a shadow without the damage mask. An
        // uncached transparent layer makes the compositor repaint the whole surface
        // while a cube menu casts a shadow, including its final dismissal.
        if self.menu.state.is_open() || self.template_open {
            use iced::advanced::{graphics::geometry::Renderer as _, Renderer as _};
            let mut frame = iced::widget::canvas::Frame::new(renderer, viewport.size());
            frame.fill_rectangle(Point::ORIGIN, viewport.size(), iced::Color::TRANSPARENT);
            renderer.with_layer(*viewport, |renderer| {
                renderer.draw_geometry(frame.into_geometry())
            });
        }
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
        if self.layout
            && matches!(
                event,
                Event::Window(iced::window::Event::Resized(_) | iced::window::Event::Rescaled(_))
            )
        {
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
            if matches!(
                shortcuts::shortcut(key, *modifiers, false, false),
                Some(shortcuts::Shortcut::UndoMove | shortcuts::Shortcut::MoveToCursor)
            ) {
                let mut focus = SearchFocus::default();
                self.content.as_widget_mut().operate(
                    &mut tree.children[0],
                    layout,
                    renderer,
                    &mut focus,
                );
                if self.composing || self.menu_invalidated || focus.0 {
                    shell.capture_event();
                    return;
                }
            }
            // TextInput normally drops focus on Escape. During preedit it
            // belongs to the candidate UI and must leave the editor intact.
            if self.composing && matches!(key, keyboard::Key::Named(keyboard::key::Named::Escape)) {
                shell.capture_event();
                return;
            }
        }
        // A MouseArea consumes the press, so nesting a second MouseArea never
        // starts the drag. Use the same hit for selection and the pointer origin.
        if !self.layout
            && matches!(
                event,
                Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
            )
        {
            let mut messages = Vec::new();
            let mut child = Shell::new(&mut messages);
            self.content.as_widget_mut().update(
                &mut tree.children[0],
                event,
                layout,
                cursor,
                renderer,
                clipboard,
                &mut child,
                viewport,
            );
            let started = std::cell::Cell::new(false);
            shell.merge(child, |message| {
                if let (Message::ListPress(hwnd), Some(point)) = (&message, cursor.position()) {
                    started.set(true);
                    Message::ListDragStart(*hwnd, point.x, point.y)
                } else {
                    message
                }
            });
            self.list_drag |= started.get();
            return;
        }
        if self.list_drag {
            match event {
                Event::Mouse(mouse::Event::CursorMoved { position }) => {
                    shell.publish(Message::ListDragMove(position.x, position.y))
                }
                Event::Keyboard(keyboard::Event::KeyPressed {
                    key: keyboard::Key::Named(keyboard::key::Named::Escape),
                    ..
                }) => {
                    self.list_drag = false;
                    shell.publish(Message::ListDragEnd);
                    shell.capture_event();
                    return;
                }
                Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)) => {
                    self.list_drag = false;
                    shell.publish(Message::ListDragEnd);
                }
                _ => {}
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
        // A visible drop zone publishes its screen first. Always clear the drag,
        // including release over the toolbar, sidebar, or outside the window.
        if self.list_drag
            && matches!(
                event,
                Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
            )
        {
            self.list_drag = false;
            shell.publish(
                cursor
                    .position()
                    .map_or(Message::ListDragEnd, Message::CardReleased),
            );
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
        let panel = self.content.as_widget_mut().overlay(
            &mut tree.children[0],
            layout,
            renderer,
            viewport,
            translation,
        )?;
        if self.menu.state.is_open() {
            Some(overlay::Element::new(Box::new(MenuPanel {
                panel,
                layout: self.layout,
                invalidated: self.composing || self.menu_invalidated,
            })))
        } else {
            Some(panel)
        }
    }
}

struct MenuPanel<'a> {
    panel: overlay::Element<'a, Message, Theme, Renderer>,
    layout: bool,
    invalidated: bool,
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
