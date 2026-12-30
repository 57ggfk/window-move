use super::{Control, Event, Message};
use iced::advanced::{
    layout, mouse, renderer,
    widget::{operation::focusable::Focusable, tree, Id, Operation, Tree},
    Clipboard, Layout, Renderer as _, Shell, Widget,
};
use iced::{Border, Color, Element, Length, Rectangle, Renderer, Size, Theme};

// The cube text button has no stable focus ID or arbitrary child content.
// Keep iced's pointer handling and expose a single Tab stop for all keycaps.
pub(super) fn button<'a>(
    control: Control,
    content: impl Into<Element<'a, Message>>,
    enabled: bool,
    recording: bool,
) -> Element<'a, Message> {
    let mut button = iced::widget::button(content)
        .padding([4, 7])
        .style(if recording {
            iced::widget::button::primary
        } else {
            |theme: &Theme, status| {
                use iced::widget::button::{Status, Style};
                let palette = theme.extended_palette();
                let pair = match status {
                    Status::Pressed => palette.primary.weak,
                    Status::Hovered => palette.background.weak,
                    _ => palette.background.base,
                };
                let mut style = Style {
                    background: Some(pair.color.into()),
                    border: Border::default()
                        .rounded(5.)
                        .width(1.)
                        .color(palette.background.strong.color),
                    text_color: pair.text,
                    ..Style::default()
                };
                if status == Status::Disabled {
                    style.text_color.a = 0.5;
                }
                style
            }
        })
        .on_press_maybe(enabled.then_some(Message::Recorder(Event::Activate(control))));
    if matches!(control, Control::Record(_)) {
        button = button.width(Length::Fill);
    }
    Element::new(FocusButton {
        control,
        enabled,
        content: button.into(),
    })
}

struct FocusButton<'a> {
    control: Control,
    enabled: bool,
    content: Element<'a, Message>,
}

#[derive(Default)]
struct Focus(bool);

impl Focusable for Focus {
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

impl Widget<Message, Theme, Renderer> for FocusButton<'_> {
    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Focus>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(Focus::default())
    }
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }
    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
        if !self.enabled {
            tree.state.downcast_mut::<Focus>().unfocus();
        }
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
    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        _: &Renderer,
        operation: &mut dyn Operation,
    ) {
        if self.enabled {
            operation.focusable(
                Some(&Id::new(self.control.id())),
                layout.bounds(),
                tree.state.downcast_mut::<Focus>(),
            );
        }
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
        if tree.state.downcast_ref::<Focus>().is_focused() {
            renderer.fill_quad(
                renderer::Quad {
                    bounds: layout.bounds().expand(2.),
                    border: Border::default()
                        .color(theme.palette().primary)
                        .width(2.)
                        .rounded(5.),
                    ..Default::default()
                },
                Color::TRANSPARENT,
            );
        }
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
        event: &iced::Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        if matches!(
            event,
            iced::Event::Mouse(mouse::Event::ButtonPressed(_))
                | iced::Event::Touch(iced::touch::Event::FingerPressed { .. })
        ) {
            tree.state.downcast_mut::<Focus>().unfocus();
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
}
