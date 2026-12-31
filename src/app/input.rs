use super::{
    arrange::Choice,
    hidden::Focus as HiddenFocus,
    recorder::{Action, Control, Event as Recorder},
    shortcuts::{self, Shortcut},
    App, Message, ViewMode,
};
use crate::hidden::HiddenId;
use iced::advanced::{
    layout, mouse, overlay, renderer,
    widget::{
        operation::focusable::{self, Focusable},
        operation::Outcome,
        Id, Operation, Tree,
    },
    Clipboard, Layout, Overlay, Shell, Widget,
};
use iced::{keyboard, Event, Point, Renderer, Theme, Vector};
use iced::{Element, Length, Rectangle, Size};
use iced_cube::context_menu;
use std::{borrow::Cow, collections::BTreeSet};

impl App {
    pub(super) fn route_input<'a>(&'a self, content: Element<'a, Message>) -> Element<'a, Message> {
        let mut last_modifiers = keyboard::Modifiers::empty();
        if self.control_pressed {
            last_modifiers |= keyboard::Modifiers::CTRL;
        }
        if self.shift_pressed {
            last_modifiers |= keyboard::Modifiers::SHIFT;
        }
        Element::new(InputLayer {
            content,
            app: self,
            blurred: self.blurred,
            list_drag: self.drag.as_ref().is_some_and(|drag| drag.list),
            composing: self.composing,
            menu_invalidated: false,
            recording: self.recording,
            hotkey_focus: self.hotkey_focus,
            hidden_focus: self.hidden_focus,
            arrange_focus: self.visible_arrangement().and(self.arrange_focus),
            hidden_selected: Cow::Borrowed(&self.hidden_selected),
            last_modifiers,
        })
    }
}

// iced dispatches a whole batch to overlays before updating the base widgets.
// Route menu keys here so earlier scroll notifications precede the command.
struct InputLayer<'a> {
    content: Element<'a, Message>,
    app: &'a App,
    blurred: bool,
    list_drag: bool,
    composing: bool,
    menu_invalidated: bool,
    recording: Option<Action>,
    hotkey_focus: Option<Control>,
    hidden_focus: HiddenFocus,
    arrange_focus: Option<Choice>,
    hidden_selected: Cow<'a, BTreeSet<HiddenId>>,
    last_modifiers: keyboard::Modifiers,
}

#[derive(Default)]
pub(super) struct ListBounds(pub(super) Rectangle);

impl Operation for ListBounds {
    fn traverse(&mut self, visit: &mut dyn FnMut(&mut dyn Operation)) {
        visit(self);
    }

    fn scrollable(
        &mut self,
        id: Option<&Id>,
        bounds: Rectangle,
        _: Rectangle,
        _: Vector,
        _: &mut dyn iced::advanced::widget::operation::Scrollable,
    ) {
        if id == Some(&Id::new(shortcuts::LIST)) {
            self.0 = bounds;
        }
    }
}

// Sidebar checkboxes and hidden-window rows share the normal Tab traversal
// with iced's focusable toolbar and status bar controls.
struct PanelTab<'a, T> {
    operation: &'a mut dyn Operation,
    controls: &'a [T],
    focus: T,
    outside: T,
    id: &'static str,
    panel: Option<Rectangle>,
}

struct TabStop(bool);

impl Focusable for TabStop {
    fn is_focused(&self) -> bool {
        self.0
    }
    fn focus(&mut self) {
        self.0 = true;
    }
    fn unfocus(&mut self) {
        self.0 = false;
    }
}

impl<T: Copy + Eq + Send + Sync> Operation for PanelTab<'_, T> {
    fn container(&mut self, id: Option<&Id>, bounds: Rectangle) {
        if id == Some(&Id::new(self.id)) {
            self.panel = Some(bounds);
        }
    }

    fn traverse(&mut self, visit: &mut dyn FnMut(&mut dyn Operation)) {
        let Some(bounds) = self.panel.take() else {
            return visit(self);
        };
        let previous = self.focus;
        self.focus = self.outside;
        for &control in self.controls {
            let mut stop = TabStop(previous == control);
            self.operation.focusable(None, bounds, &mut stop);
            if stop.is_focused() {
                self.focus = control;
            }
        }
    }

    fn focusable(&mut self, id: Option<&Id>, bounds: Rectangle, state: &mut dyn Focusable) {
        self.operation.focusable(id, bounds, state);
    }
}

#[derive(Default)]
enum EditorFocus {
    #[default]
    None,
    Search,
    Settings,
    Recorder(Control),
}

impl Operation for EditorFocus {
    fn focusable(&mut self, id: Option<&Id>, _: Rectangle, state: &mut dyn Focusable) {
        if state.is_focused() {
            *self = if id == Some(&Id::new(shortcuts::SEARCH)) {
                Self::Search
            } else if let Some(control) = id.and_then(Control::from_id) {
                Self::Recorder(control)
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
    // iced delivers the full event batch before App::update. A newly checked
    // row enables Restore selected for the very next Tab in the same batch.
    fn track_hidden_press(&mut self, id: HiddenId) {
        self.hidden_focus = HiddenFocus::Row(id);
        super::hidden::toggle_row(self.hidden_selected.to_mut(), id);
    }

    fn route_hidden_key(
        &mut self,
        key: &keyboard::Key,
        repeat: bool,
        shell: &mut Shell<'_, Message>,
    ) -> bool {
        use keyboard::key::Named;
        let keyboard::Key::Named(named) = key else {
            return false;
        };
        if !self.app.hidden_panel || self.list_drag || self.app.drag.is_some() {
            return false;
        }
        match named {
            Named::Escape => {}
            Named::ArrowUp
            | Named::ArrowDown
            | Named::Home
            | Named::End
            | Named::Space
            | Named::Enter
                if self.hidden_focus != HiddenFocus::Outside => {}
            _ => return false,
        }
        if !self.last_modifiers.is_empty()
            || self.composing
            || self.menu_invalidated
            || (repeat && !matches!(named, Named::ArrowUp | Named::ArrowDown))
        {
            return true;
        }
        match named {
            Named::Escape => shell.publish(Message::ShowHiddenPanel(false)),
            Named::Space | Named::Enter => match self.hidden_focus {
                HiddenFocus::Row(id) => {
                    self.track_hidden_press(id);
                    shell.publish(Message::HiddenPress(id));
                }
                HiddenFocus::Selected => shell.publish(Message::HiddenRestoreSelected),
                HiddenFocus::All => shell.publish(Message::HiddenRestoreAll),
                HiddenFocus::Back => shell.publish(Message::ShowHiddenPanel(false)),
                HiddenFocus::Outside => return false,
            },
            _ => {
                // Also reveal a focused row scrolled out of view with the wheel.
                self.hidden_focus = self.app.hidden_row_focus(self.hidden_focus, *named);
                shell.publish(Message::HiddenFocus(self.hidden_focus));
            }
        }
        true
    }

    fn sync_hidden_focus(&mut self, focus: HiddenFocus, shell: &mut Shell<'_, Message>) {
        if self.app.hidden_panel && self.hidden_focus != focus {
            self.hidden_focus = focus;
            shell.publish(Message::HiddenFocus(focus));
        }
    }

    fn focused_control(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
    ) -> Option<Control> {
        let mut focus = EditorFocus::default();
        self.operate(tree, layout, renderer, &mut focus);
        match focus {
            EditorFocus::Recorder(control) => Some(control),
            _ => None,
        }
    }

    fn sync_focus(&mut self, focus: Option<Control>, shell: &mut Shell<'_, Message>) {
        if self.hotkey_focus != focus {
            self.hotkey_focus = focus;
            self.recording = None;
            shell.publish(Message::Recorder(Recorder::Focus(focus)));
        }
    }

    fn activate_control(
        &mut self,
        control: Control,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
    ) {
        let target = control.id();
        self.operate(tree, layout, renderer, &mut focusable::focus(target.into()));
        self.hotkey_focus = Some(control);
        self.recording = match control {
            Control::Record(action) => Some(action),
            _ => None,
        };
    }

    fn record_key(&mut self, event: &keyboard::Event, shell: &mut Shell<'_, Message>) -> bool {
        use crate::global_hotkey::HotKey;
        use keyboard::{key::Named, Key, Modifiers};
        let capture = match event {
            keyboard::Event::ModifiersChanged(modifiers) => Recorder::Preview(*modifiers),
            keyboard::Event::KeyReleased { .. }
            | keyboard::Event::KeyPressed { repeat: true, .. } => return true,
            keyboard::Event::KeyPressed {
                key,
                modifiers,
                physical_key,
                location,
                ..
            } => match key {
                Key::Named(Named::Tab)
                    if modifiers.is_empty() || *modifiers == Modifiers::SHIFT =>
                {
                    self.recording = None;
                    shell.publish(Message::Recorder(Recorder::Cancel));
                    return false;
                }
                Key::Named(Named::Escape) if modifiers.is_empty() => Recorder::Cancel,
                Key::Named(Named::Backspace | Named::Delete) if modifiers.is_empty() => {
                    Recorder::Capture(None)
                }
                Key::Named(
                    Named::Control
                    | Named::Shift
                    | Named::Alt
                    | Named::AltGraph
                    | Named::Super
                    | Named::Meta,
                ) => return true,
                _ => match HotKey::from_press(key, *physical_key, *location, *modifiers) {
                    Some(key) => Recorder::Capture(Some(key)),
                    None => Recorder::Invalid,
                },
            },
        };
        if matches!(capture, Recorder::Cancel | Recorder::Capture(None))
            || matches!(capture, Recorder::Capture(Some(key)) if !key.reserved())
        {
            self.recording = None;
        }
        shell.publish(Message::Recorder(capture));
        true
    }

    fn menu_open(&self) -> bool {
        self.app.menu.state.is_open()
    }

    fn can_focus_search(&self) -> bool {
        self.app.drag.is_none()
            && self.app.multi_select.preview.is_none()
            && self.app.arrange_preview.is_none()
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
        let target = *menu.state.target()?;
        menu.state
            .key_event(&context_menu::default_keymap(), press, target)
            .map(|event| Message::Menu(menu.generation, event))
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
        if self.menu_open() {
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
        // Publish state changes before the next widget message, including a
        // mouse press in this same iced batch. A subscription would run later.
        match event {
            Event::Keyboard(keyboard::Event::ModifiersChanged(modifiers)) => {
                self.last_modifiers = *modifiers;
                shell.publish(Message::ControlPressed(modifiers.control()));
                shell.publish(Message::ShiftPressed(modifiers.shift()));
            }
            Event::Window(iced::window::Event::Unfocused) => {
                self.last_modifiers = keyboard::Modifiers::empty();
                self.list_drag = false;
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
        // The app snapshot only changes after the entire iced batch. Mirror
        // recording transitions here before menu and shortcut dispatch.
        if self.app.settings.is_some() {
            match event {
                Event::Mouse(mouse::Event::ButtonPressed(_))
                | Event::Touch(iced::touch::Event::FingerPressed { .. }) => {
                    self.sync_focus(None, shell)
                }
                Event::Window(iced::window::Event::Unfocused) => {
                    self.recording = None;
                    self.hotkey_focus = None;
                }
                Event::Window(iced::window::Event::Focused) => {
                    let focus = self.focused_control(tree, layout, renderer);
                    self.sync_focus(focus, shell);
                }
                Event::InputMethod(_) if self.composing => self.recording = None,
                Event::Keyboard(key) if self.recording.is_some() => {
                    let focus = self.focused_control(tree, layout, renderer);
                    self.sync_focus(focus, shell);
                    if self.recording.is_some() && self.record_key(key, shell) {
                        shell.capture_event();
                        return;
                    }
                }
                Event::Keyboard(keyboard::Event::KeyPressed {
                    key:
                        keyboard::Key::Named(keyboard::key::Named::Enter | keyboard::key::Named::Space),
                    modifiers,
                    repeat,
                    ..
                }) if modifiers.is_empty() && !self.menu_open() => {
                    if let Some(control) = self.focused_control(tree, layout, renderer) {
                        if !repeat && !self.blurred && !self.composing && !self.menu_invalidated {
                            self.activate_control(control, tree, layout, renderer);
                            shell.publish(Message::Recorder(Recorder::Activate(control)));
                        }
                        shell.capture_event();
                        return;
                    }
                }
                _ => {}
            }
        }
        if matches!(
            event,
            Event::Mouse(mouse::Event::ButtonPressed(_))
                | Event::Touch(iced::touch::Event::FingerPressed { .. })
        ) {
            self.sync_hidden_focus(HiddenFocus::Outside, shell);
            if self.arrange_focus.take().is_some() {
                shell.publish(Message::ArrangeFocus(None));
            }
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
        let mut tab = None;
        if let Event::Keyboard(keyboard::Event::KeyPressed {
            key,
            modifiers,
            repeat,
            ..
        }) = event
        {
            self.last_modifiers = *modifiers;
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
            if matches!(key, keyboard::Key::Named(keyboard::key::Named::Tab))
                && (modifiers.is_empty() || *modifiers == keyboard::Modifiers::SHIFT)
                && !self.composing
                && !self.menu_invalidated
            {
                tab = Some(modifiers.shift());
            }
            if command == Some(Shortcut::Find) {
                // Focus synchronously so the next character in this batch is
                // delivered to the search editor, not the previous control.
                if self.can_focus_search() {
                    self.sync_hidden_focus(HiddenFocus::Outside, shell);
                    self.sync_focus(None, shell);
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
            if let (
                Some(choice),
                keyboard::Key::Named(keyboard::key::Named::Space | keyboard::key::Named::Enter),
            ) = (self.arrange_focus, key)
            {
                if modifiers.is_empty() && !repeat && !self.composing && !self.menu_invalidated {
                    shell.publish(Message::ArrangeToggle(choice));
                }
                shell.capture_event();
                return;
            }
            if self.route_hidden_key(key, *repeat, shell) {
                shell.capture_event();
                return;
            }
            if command.is_some() {
                let mut editor = EditorFocus::default();
                self.operate(tree, layout, renderer, &mut editor);
                let in_hidden_list =
                    self.app.hidden_panel && self.hidden_focus != HiddenFocus::Outside;
                if (in_hidden_list || !matches!(editor, EditorFocus::None))
                    && matches!(command, Some(Shortcut::UndoMove | Shortcut::MoveToCursor))
                {
                    shell.capture_event();
                    return;
                }
                if matches!(editor, EditorFocus::Settings | EditorFocus::Recorder(_)) {
                    command = None;
                } else if matches!(editor, EditorFocus::Search)
                    && matches!(
                        command,
                        Some(
                            Shortcut::Next
                                | Shortcut::Previous
                                | Shortcut::ExtendNext
                                | Shortcut::ExtendPrevious
                        )
                    )
                    && self.can_focus_results()
                {
                    self.operate(tree, layout, renderer, &mut focusable::unfocus());
                }
            }
        }
        // A MouseArea consumes the press, so nesting a second MouseArea never
        // starts the drag. Use the same hit for selection and the pointer origin.
        let left_press = matches!(
            event,
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
        );
        let list_press = self.app.view.mode() == ViewMode::List && left_press;
        let hidden_press = self.app.hidden_panel
            && (left_press
                || matches!(
                    event,
                    Event::Touch(iced::touch::Event::FingerPressed { .. })
                ));
        if list_press || hidden_press {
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
            let pressed_row = std::cell::Cell::new(None);
            let shift = self.last_modifiers.shift();
            let control = self.last_modifiers.control();
            shell.merge(child, |message| {
                if let Message::HiddenPress(id) = message {
                    pressed_row.set(Some(id));
                }
                if !list_press {
                    return message;
                }
                if let (Message::ListPress(hwnd), Some(point)) = (&message, cursor.position()) {
                    if shift || control {
                        return Message::ListRangeSelect(*hwnd, shift, control);
                    }
                    started.set(true);
                    Message::ListDragStart(*hwnd, point.x, point.y)
                } else {
                    message
                }
            });
            if let Some(id) = pressed_row.get() {
                self.track_hidden_press(id);
            }
            if started.get() && self.app.screens.len() > 1 {
                // Measure the actual scrollable, including the wrapped toolbar and status bar.
                let mut list = ListBounds::default();
                self.operate(tree, layout, renderer, &mut list);
                shell.publish(Message::ListBounds(list.0));
            }
            self.list_drag |= started.get();
            return;
        }
        if self.list_drag {
            match event {
                Event::Window(
                    iced::window::Event::Resized(_) | iced::window::Event::Rescaled(_),
                ) => {
                    self.list_drag = false;
                    shell.publish(Message::ListDragEnd);
                }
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
                    // A pending click may still open the context menu. Once the
                    // picker is visible the right press only cancels the drag.
                    if self.app.list_drag_panel.is_some() {
                        shell.capture_event();
                        return;
                    }
                }
                _ => {}
            }
        }
        if self.app.settings.is_some()
            && matches!(
                event,
                Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
                    | Event::Touch(iced::touch::Event::FingerLifted { .. })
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
            let activation = std::cell::Cell::new(None);
            shell.merge(child, |message| {
                if let Message::Recorder(Recorder::Activate(control)) = message {
                    activation.set(Some(control));
                }
                message
            });
            if let Some(control) = activation.get() {
                self.activate_control(control, tree, layout, renderer);
            }
        } else {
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
        if let Some(backwards) = tab.filter(|_| !shell.is_event_captured()) {
            // Let an open select close on Tab, then move focus synchronously
            // so any following key in this batch reaches the new control.
            let mut focus: Box<dyn Operation> = if backwards {
                Box::new(focusable::focus_previous())
            } else {
                Box::new(focusable::focus_next())
            };
            let controls = self
                .app
                .hidden_panel
                .then(|| self.app.hidden_controls(!self.hidden_selected.is_empty()));
            loop {
                if let Some(controls) = &controls {
                    let mut tab = PanelTab {
                        id: "hidden-panel",
                        outside: HiddenFocus::Outside,
                        operation: focus.as_mut(),
                        controls,
                        focus: self.hidden_focus,
                        panel: None,
                    };
                    self.operate(tree, layout, renderer, &mut tab);
                    self.sync_hidden_focus(tab.focus, shell);
                } else if self.app.visible_arrangement().is_some() {
                    let mut tab = PanelTab {
                        id: "arrange-options",
                        outside: None,
                        operation: focus.as_mut(),
                        controls: &Choice::ALL.map(Some),
                        focus: self.arrange_focus,
                        panel: None,
                    };
                    self.operate(tree, layout, renderer, &mut tab);
                    if self.arrange_focus != tab.focus {
                        self.arrange_focus = tab.focus;
                        shell.publish(Message::ArrangeFocus(tab.focus));
                    }
                } else {
                    self.operate(tree, layout, renderer, focus.as_mut());
                }
                let Outcome::Chain(step) = focus.finish() else {
                    break;
                };
                focus = step;
            }
            if self.app.settings.is_some() {
                let focus = self.focused_control(tree, layout, renderer);
                self.sync_focus(focus, shell);
            }
            let mut reveal = iced::advanced::widget::operation::scope(
                Id::new("side-panel"),
                shortcuts::Reveal::sidebar_focus(),
            );
            self.operate(tree, layout, renderer, &mut reveal);
            if let Outcome::Chain(mut scroll) = reveal.finish() {
                self.operate(tree, layout, renderer, scroll.as_mut());
            }
            shell.capture_event();
            shell.request_redraw();
        }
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
