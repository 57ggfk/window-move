use super::*;
use iced::advanced::{input_method::Event as Ime, widget::operation::Outcome};
use iced::futures::{executor::block_on, StreamExt};
use iced::keyboard::{self, key::Named, Key, Modifiers};
use iced::Event;
use iced_runtime::{user_interface::Cache, Action, UserInterface};

pub(super) fn press(key: Key, modifiers: Modifiers, text: Option<&str>) -> Event {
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

pub(super) fn named(key: Named) -> Event {
    press(Key::Named(key), Modifiers::empty(), None)
}

fn find() -> Event {
    press(Key::Character("f".into()), Modifiers::CTRL, None)
}

impl View {
    fn focus(&mut self, app: &App, id: &'static str) {
        let mut renderer = iced::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.));
        let mut ui = UserInterface::build(
            app.view(),
            Size::new(1080., 440.),
            std::mem::take(&mut self.cache),
            &mut renderer,
        );
        ui.operate(
            &renderer,
            &mut iced::advanced::widget::operation::focusable::focus(id.into()),
        );
        self.cache = ui.into_cache();
    }
}

#[test]
fn recorder_captures_find_in_the_activation_batch() {
    for start in [Named::Enter, Named::Space] {
        let mut app = sample();
        app.settings = Some(view::Section::ForegroundHotKey);
        let mut view = View::default();
        view.focus(&app, "toggle-binding");
        let messages = view.send(&mut app, &[named(start), find()]);
        // No native HWND in this fixture. The failed attempt must name the
        // captured chord, and the next character must not reach search.
        assert!(
            app.status.contains("Ctrl + F"),
            "{messages:?} {}",
            app.status
        );
        view.send(
            &mut app,
            &[press(
                Key::Character("x".into()),
                Modifiers::empty(),
                Some("x"),
            )],
        );
        assert!(app.query.is_empty());
    }
}

#[test]
fn recorder_cancels_without_saving_or_dispatching_shortcuts() {
    for cancel in [
        named(Named::Escape),
        Event::Window(iced::window::Event::Unfocused),
        Event::InputMethod(Ime::Opened),
        Event::InputMethod(Ime::Preedit("候".into(), None)),
        Event::Mouse(ButtonPressed(Button::Left)),
    ] {
        let mut app = sample();
        app.settings = Some(view::Section::ForegroundHotKey);
        app.configured[1] = crate::global_hotkey::HotKey::parse("ctrl+f8");
        let old = app.configured;
        app.query = "Fixture".into();
        let mut view = View::default();
        view.focus(&app, "foreground-binding");
        let mut repeat = find();
        if let Event::Keyboard(keyboard::Event::KeyPressed { repeat, .. }) = &mut repeat {
            *repeat = true;
        }
        let messages = view.send(
            &mut app,
            &[
                named(Named::Space),
                Event::Keyboard(keyboard::Event::ModifiersChanged(
                    Modifiers::CTRL | Modifiers::LOGO,
                )),
                named(Named::Control),
                repeat,
            ],
        );
        assert_eq!(app.recording, Some(recorder::Action::Move), "{messages:?}");
        assert_eq!(app.hotkey_caps(recorder::Action::Move), ["Ctrl", "Win"]);
        let messages = view.send(&mut app, &[cancel]);
        assert!(app.recording.is_none(), "{messages:?}");
        assert!(app.hotkey_modifiers.is_empty());
        assert_eq!(app.configured, old);
        assert_eq!(app.query, "Fixture");
        assert!(app.status.is_empty());
        assert!(!messages.iter().any(|m| matches!(
            m,
            Message::Shortcut(_) | Message::Recorder(recorder::Event::Capture(_))
        )));
    }
}

#[test]
fn recorder_tab_transfers_focus_and_clear_is_explicit() {
    use recorder::{Action, Control, Event as Recording};
    let mut app = sample();
    app.settings = Some(view::Section::ForegroundHotKey);
    app.configured[0] = crate::global_hotkey::HotKey::parse("ctrl+f8");
    let mut view = View::default();
    view.focus(&app, "toggle-binding");
    view.send(&mut app, &[named(Named::Enter), named(Named::Tab)]);
    assert_eq!(app.recording, None);
    assert_eq!(app.hotkey_focus, Some(Control::Clear(Action::Toggle)));
    let back = press(Key::Named(Named::Tab), Modifiers::SHIFT, None);
    view.send(&mut app, &[named(Named::Tab)]);
    assert_eq!(app.hotkey_focus, Some(Control::Reset(Action::Toggle)));
    view.send(&mut app, &[back.clone()]);
    assert_eq!(app.hotkey_focus, Some(Control::Clear(Action::Toggle)));
    view.send(&mut app, &[back]);
    assert_eq!(app.hotkey_focus, Some(Control::Record(Action::Toggle)));
    for clear in [Named::Backspace, Named::Delete] {
        let messages = view.send(&mut app, &[named(Named::Enter), named(clear)]);
        assert!(
            messages
                .iter()
                .any(|msg| matches!(msg, Message::Recorder(Recording::Capture(None)))),
            "{messages:?}"
        );
        assert!(app.recording.is_none());
        assert!(
            app.configured[0].is_some(),
            "missing HWND must preserve the old binding"
        );
    }
}

#[test]
fn recorder_enable_and_restore_controls_use_keyboard_activation() {
    use recorder::{Action, Control, Event as Recording};
    let mut app = sample();
    app.settings = Some(view::Section::ForegroundHotKey);
    app.configured[0] = crate::global_hotkey::HotKey::parse("ctrl+f8");
    let mut view = View::default();

    view.focus(&app, "toggle-enabled");
    let messages = view.send(&mut app, &[named(Named::Enter)]);
    assert!(messages.iter().any(|message| matches!(
        message,
        Message::Recorder(Recording::Activate(Control::Enable(Action::Toggle)))
    )));
    assert_eq!(app.hotkey_focus, Some(Control::Enable(Action::Toggle)));
    assert_eq!(app.recording, None);

    view.focus(&app, "toggle-reset");
    let messages = view.send(&mut app, &[named(Named::Space)]);
    assert!(messages.iter().any(|message| matches!(
        message,
        Message::Recorder(Recording::Activate(Control::Reset(Action::Toggle)))
    )));
    assert_eq!(app.hotkey_focus, Some(Control::Reset(Action::Toggle)));
    assert_eq!(app.recording, None);
}

#[test]
fn recorder_rejects_invalid_input_then_consumes_application_shortcuts() {
    let mut app = sample();
    app.settings = Some(view::Section::ForegroundHotKey);
    let mut view = View::default();
    view.focus(&app, "hide-foreground-binding");
    view.send(
        &mut app,
        &[
            named(Named::Enter),
            named(Named::F2),
            press(Key::Character("!".into()), Modifiers::CTRL, None),
        ],
    );
    assert_eq!(app.status, app.tr("hotkey_invalid"));
    view.send(
        &mut app,
        &[press(Key::Named(Named::F4), Modifiers::ALT, None)],
    );
    assert!(app.status.contains("Alt + F4"));
    assert_eq!(app.recording, Some(recorder::Action::Hide));
    let messages = view.send(
        &mut app,
        &[press(
            Key::Character("m".into()),
            Modifiers::CTRL | Modifiers::SHIFT,
            None,
        )],
    );
    assert!(!messages
        .iter()
        .any(|msg| matches!(msg, Message::Shortcut(_))));
    assert_eq!(app.recording, None);
    assert!(app.status.contains("Ctrl + Shift + M"));
}

#[test]
fn shortcut_ctrl_and_click_in_one_batch_extend_then_reduce_the_selection() {
    let mut app = sample();
    app.select_window(22, false);
    let mut view = View::default();
    let click = [
        Event::Keyboard(keyboard::Event::ModifiersChanged(Modifiers::CTRL)),
        Event::Mouse(ButtonPressed(Button::Left)),
        Event::Mouse(mouse::Event::ButtonReleased(Button::Left)),
        Event::Keyboard(keyboard::Event::ModifiersChanged(Modifiers::empty())),
    ];
    let messages = view.send(&mut app, &click);
    assert_eq!(app.selected_handles(), [11, 22], "{messages:?}");
    assert!(!app.control_pressed);
    view.send(&mut app, &click);
    assert_eq!(app.selected_handles(), [22]);
    assert_eq!(app.selected, Some(22));
}

#[test]
fn shortcut_shift_and_click_extends_the_selection_like_ctrl() {
    let mut app = sample();
    app.select_window(22, false);
    let mut view = View::default();
    let click = [
        Event::Keyboard(keyboard::Event::ModifiersChanged(Modifiers::SHIFT)),
        Event::Mouse(ButtonPressed(Button::Left)),
        Event::Mouse(mouse::Event::ButtonReleased(Button::Left)),
        Event::Keyboard(keyboard::Event::ModifiersChanged(Modifiers::empty())),
    ];
    let messages = view.send(&mut app, &click);
    assert_eq!(app.selected_handles(), [11, 22], "{messages:?}");
    assert!(!app.control_pressed);
}

#[test]
fn shortcut_template_escape_does_not_clear_the_query() {
    let mut app = sample();
    app.query = "Fixture".into();
    app.select_window(11, false);
    open_templates(&mut app);
    let mut view = View::default();
    view.send(&mut app, &[named(Named::Escape)]);
    assert_eq!(app.menu.state.menu().depth(), 1);
    view.send(&mut app, &[named(Named::Escape)]);
    assert!(!app.menu.state.is_open());
    assert_eq!(app.query, "Fixture");
}

#[test]
fn shortcut_template_scroll_and_blur_retire_the_highlight() {
    for event in [
        wheel(-88.),
        Event::Window(iced::window::Event::Unfocused),
        Event::InputMethod(Ime::Opened),
    ] {
        let mut app = long_list();
        app.select_window(11, false);
        open_templates(&mut app);
        let generation = app.menu.generation;
        let mut view = View::default();
        view.send(&mut app, &[named(Named::ArrowRight)]);
        assert!(matches!(
            app.menu.state.menu().highlighted(),
            Some(MenuItem::Template(_))
        ));
        let messages = view.send(&mut app, &[event, named(Named::Enter)]);
        assert!(app.status.is_empty(), "{messages:?}");
        assert_eq!(app.selected, Some(11));
        assert_ne!(app.menu.generation, generation, "{messages:?}");
    }
}

#[test]
fn shortcut_find_then_down_then_enter_in_one_batch_activates_only_the_result() {
    let mut app = sample();
    let mut view = View::default();
    let messages = view.send(
        &mut app,
        &[find(), named(Named::ArrowDown), named(Named::Enter)],
    );
    let commands: Vec<_> = messages
        .iter()
        .filter_map(|msg| match msg {
            Message::Shortcut(key) => Some(*key),
            _ => None,
        })
        .collect();
    assert_eq!(
        commands,
        [shortcuts::Shortcut::Next, shortcuts::Shortcut::Activate]
    );
    assert!(app.status.contains("失效"), "{messages:?}");
}

#[test]
fn shortcut_repeat_and_ime_do_not_run_an_extra_command() {
    let mut app = sample();
    let mut view = View::default();
    let mut repeat = named(Named::ArrowDown);
    if let Event::Keyboard(keyboard::Event::KeyPressed { repeat, .. }) = &mut repeat {
        *repeat = true;
    }
    let messages = view.send(&mut app, &[named(Named::ArrowDown), repeat.clone(), repeat]);
    assert_eq!(
        messages
            .iter()
            .filter(|msg| matches!(msg, Message::Shortcut(_)))
            .count(),
        1
    );
    assert_eq!(app.selected, Some(11));
    let messages = view.send(
        &mut app,
        &[
            Event::InputMethod(Ime::Opened),
            Event::InputMethod(Ime::Preedit("选".into(), None)),
            named(Named::ArrowDown),
            named(Named::Enter),
            Event::InputMethod(Ime::Closed),
            named(Named::Enter),
        ],
    );
    assert!(!messages
        .iter()
        .any(|msg| matches!(msg, Message::Shortcut(_))));
    assert_eq!(app.selected, Some(11));
}

#[test]
fn shortcut_focus_loss_before_enter_cannot_activate_after_refocus() {
    let mut app = sample();
    app.select_window(11, false);
    let messages = View::default().send(
        &mut app,
        &[
            Event::Window(iced::window::Event::Unfocused),
            named(Named::Enter),
            Event::Window(iced::window::Event::Focused),
        ],
    );
    assert_eq!(app.selected, Some(11), "{messages:?}");
    assert!(app.status.is_empty());
    assert!(!app.blurred);
}

#[test]
fn shortcut_find_accepts_the_first_character_in_the_same_batch_in_both_views() {
    for mode in [ViewMode::List, ViewMode::Layout] {
        let mut app = sample();
        app.view.group.update(toggle_group::Event::Toggle(mode));
        let mut view = View::default();
        let messages = view.send(
            &mut app,
            &[
                find(),
                press(Key::Character("x".into()), Modifiers::empty(), Some("x")),
                named(Named::Enter),
            ],
        );
        assert_eq!(app.query, "x", "{mode:?} {messages:?}");
        assert!(!messages
            .iter()
            .any(|m| matches!(m, Message::Shortcut(shortcuts::Shortcut::Activate))));
    }
}

#[test]
fn arrange_context_keyboard_selects_each_direction_and_opens_preview_only() {
    use crate::templates::LayoutTemplate;
    let mut app = sample();
    app.select_window(11, false);
    let mut view = View::default();
    let before = app.windows.clone();
    for template in [LayoutTemplate::TileHorizontal, LayoutTemplate::TileVertical] {
        press_row(&mut app, 0, Button::Right);
        for key in [
            Named::End,
            Named::ArrowUp,
            Named::ArrowUp,
            Named::ArrowRight,
            Named::End,
        ] {
            view.send(&mut app, &[named(key)]);
        }
        if template == LayoutTemplate::TileHorizontal {
            view.send(&mut app, &[named(Named::ArrowUp)]);
        }
        let tree = app.accessibility_tree();
        let id = format!("window-move:menu:{}", template.label_key());
        assert!(tree.nodes[tree.find(&id).unwrap()].focused);
        view.send(&mut app, &[named(Named::Enter)]);
        assert_eq!(app.arrange_preview.as_ref().unwrap().template, template);
        assert!(app.last_move.is_none());
        assert_eq!(app.windows, before);
        view.send(&mut app, &[named(Named::Escape)]);
        assert!(app.arrange_preview.is_none());
    }
}

#[test]
fn shortcut_batch_selection_blocks_single_window_commands_until_navigation() {
    let mut app = sample();
    app.select_window(11, false);
    app.select_window(22, true);
    let mut view = View::default();
    view.send(&mut app, &[named(Named::Enter)]);
    assert_eq!(app.selected_handles(), [11, 22]);
    view.send(&mut app, &[named(Named::ArrowUp)]);
    assert_eq!(app.selected, Some(11));
    assert_eq!(app.selected_handles(), [11]);
}

// Keep the real focus, scroll and overlay state across updates. iced processes
// the entire overlay batch before the base widgets.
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
        // The fixed toolbar leaves row one at y=80..164. The menu fixture uses row two.
        let y = if events.contains(&Event::Mouse(ButtonPressed(Button::Left))) {
            115.
        } else {
            190.
        };
        let _ = ui.update(
            events,
            mouse::Cursor::Available(Point::new(x, y)),
            &mut renderer,
            &mut clipboard::Null,
            &mut messages,
        );
        self.cache = ui.into_cache();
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
