use super::*;
use iced::advanced::{input_method::Event as Ime, subscription, widget::operation::Outcome};
use iced::futures::{executor::block_on, stream, StreamExt};
use iced::keyboard::{self, key::Named, Key, Modifiers};
use iced::Event;
use iced_runtime::{user_interface::Cache, Action, UserInterface};

fn press(key: Key, modifiers: Modifiers, text: Option<&str>) -> Event {
    Event::Keyboard(keyboard::Event::KeyPressed {
        modified_key: key.clone(),
        key,
        physical_key: keyboard::key::Physical::Unidentified(
            keyboard::key::NativeCode::Unidentified,
        ),
        location: keyboard::Location::Standard,
        modifiers,
        text: text.map(Into::into),
        repeat: false,
    })
}

fn named(key: Named) -> Event {
    press(Key::Named(key), Modifiers::empty(), None)
}

fn find() -> Event {
    press(Key::Character("f".into()), Modifiers::CTRL, None)
}

// Keep the real focus, scroll and overlay state across updates. iced processes
// the entire overlay batch before the base widgets, then broadcasts statuses.
#[derive(Default)]
struct View {
    cache: Cache,
}

impl View {
    fn send(&mut self, app: &mut App, events: &[Event]) -> Vec<Message> {
        let mut renderer = iced::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.));
        let size = Size::new(1080., 440.);
        let mut ui = UserInterface::build(
            app.view(),
            size,
            std::mem::take(&mut self.cache),
            &mut renderer,
        );
        let mut messages = Vec::new();
        let x = if app.menu.state.is_open() { 80. } else { 150. };
        let (_, statuses) = ui.update(
            events,
            mouse::Cursor::Available(Point::new(x, 190.)),
            &mut renderer,
            &mut clipboard::Null,
            &mut messages,
        );
        self.cache = ui.into_cache();
        let window = iced::window::Id::unique();
        let input = events
            .to_vec()
            .into_iter()
            .zip(statuses)
            .map(move |(event, status)| subscription::Event::Interaction {
                window,
                event,
                status,
            });
        let keys = shortcuts::subscription(app.menu.state.is_open());
        let recipe = subscription::into_recipes(keys).pop().unwrap();
        let output = recipe.stream(Box::pin(stream::iter(input)));
        messages.extend(block_on(output.collect::<Vec<_>>()));
        for message in messages.iter().cloned() {
            let task = match message {
                Message::Shortcut(key) => app.handle_shortcut(key, true),
                other => app.update(other),
            };
            if let Some(mut actions) = iced_runtime::task::into_stream(task) {
                while let Some(Action::Widget(mut operation)) = block_on(actions.next()) {
                    let mut ui = UserInterface::build(
                        app.view(),
                        size,
                        std::mem::take(&mut self.cache),
                        &mut renderer,
                    );
                    loop {
                        ui.operate(&renderer, operation.as_mut());
                        let Outcome::Chain(next) = operation.finish() else {
                            break;
                        };
                        operation = next;
                    }
                    self.cache = ui.into_cache();
                }
            }
        }
        messages
    }
}

fn interrupted_menu(events: &[Event]) -> App {
    let mut app = long_list();
    let mut view = View::default();
    app.query = "Fixture".into();
    view.send(&mut app, &[find()]);
    view.send(&mut app, &[Event::Mouse(ButtonPressed(Button::Right))]);
    assert_eq!(app.selected, Some(22));
    for _ in 0..4 {
        view.send(&mut app, &[named(Named::ArrowDown)]);
    }
    assert_eq!(
        app.menu.state.menu().highlighted(),
        Some(MenuItem::Command(Command::Action(WindowAction::Maximize)))
    );
    let stale = activate(&app, Command::Action(WindowAction::Maximize));
    let messages = view.send(&mut app, events);
    assert!(app.status.is_empty(), "{messages:?}");
    assert_eq!(app.selected, Some(22));
    assert!(!messages
        .iter()
        .any(|msg| matches!(msg, Message::Shortcut(_))));
    let _ = app.update(stale);
    assert!(app.status.is_empty());
    assert_eq!(app.selected, Some(22));
    app
}

#[test]
fn blur_before_enter_invalidates_the_menu() {
    let app = interrupted_menu(&[
        Event::Window(iced::window::Event::Unfocused),
        named(Named::Enter),
    ]);
    assert!(!app.menu.state.is_open());
}

#[test]
fn composition_before_enter_blocks_the_highlighted_command() {
    let app = interrupted_menu(&[
        Event::InputMethod(Ime::Opened),
        Event::InputMethod(Ime::Preedit("拼".into(), None)),
        named(Named::Enter),
    ]);
    assert!(app.composing);
    assert!(app.menu.state.is_open());
}

#[test]
fn ending_composition_in_the_same_batch_does_not_revive_the_old_command() {
    let app = interrupted_menu(&[
        Event::InputMethod(Ime::Opened),
        Event::InputMethod(Ime::Closed),
        named(Named::Enter),
    ]);
    assert!(!app.composing);
    assert!(app.menu.state.is_open());
}

#[test]
fn scrolling_before_enter_invalidates_the_menu() {
    let app = interrupted_menu(&[wheel(-88.), named(Named::Enter)]);
    assert!(app.list_scroll_y > 0.);
    assert!(!app.menu.state.is_open());
}

#[test]
fn ime_escape_preserves_editing_and_consumes_the_next_enter() {
    let mut app = sample();
    app.query = "Fixture".into();
    app.selected = Some(22);
    let mut view = View::default();
    view.send(&mut app, &[find()]);
    view.send(
        &mut app,
        &[
            Event::InputMethod(Ime::Opened),
            Event::InputMethod(Ime::Preedit("拼".into(), None)),
            named(Named::Escape),
            Event::InputMethod(Ime::Closed),
        ],
    );
    assert_eq!(app.query, "Fixture");
    let input = press(Key::Character("f".into()), Modifiers::empty(), Some("f"));
    let messages = view.send(&mut app, &[input, named(Named::Enter)]);
    assert!(
        matches!(
            messages.as_slice(),
            [Message::Query(_), Message::SearchSubmitted]
        ),
        "{messages:?}"
    );
    assert!(app.query.contains('f'));
    assert_eq!(app.selected, Some(22));
    assert!(app.status.is_empty());
}
