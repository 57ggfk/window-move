use super::*;
use crate::model::{Rect, WindowState};
use iced::keyboard::{key::Named, Key, Modifiers};

fn window(hwnd: usize, screen: usize, title: &str) -> WindowInfo {
    WindowInfo {
        hwnd,
        pid: 1,
        title: title.into(),
        program: "fixture.exe".into(),
        screen,
        rect: Rect {
            left: 0,
            top: 0,
            right: 400,
            bottom: 300,
        },
        state: WindowState::Normal,
        topmost: false,
    }
}

fn range_app() -> App {
    App {
        windows: vec![
            window(11, 0, "A"),
            window(22, 0, "B"),
            window(33, 1, "C"),
            window(44, 1, "D"),
            window(55, 2, "E"),
        ],
        ..App::default()
    }
}

fn key_event(key: Key, modifiers: Modifiers) -> iced::Event {
    iced::Event::Keyboard(iced::keyboard::Event::KeyPressed {
        key: key.clone(),
        modified_key: key,
        physical_key: iced::keyboard::key::Physical::Unidentified(
            iced::keyboard::key::NativeCode::Unidentified,
        ),
        location: iced::keyboard::Location::Standard,
        modifiers,
        text: None,
        repeat: false,
    })
}

#[test]
fn shift_click_expands_and_contracts_the_visible_range_from_anchor() {
    let mut app = range_app();
    let _ = app.select_with_modifiers(22, false, false);
    let _ = app.select_with_modifiers(44, true, false);
    assert_eq!(app.selected_handles(), vec![22, 33, 44]);
    assert_eq!(app.selected, Some(44));
    assert_eq!(app.range_anchor(), Some(22));

    let _ = app.select_with_modifiers(33, true, false);
    assert_eq!(app.selected_handles(), vec![22, 33]);
    assert_eq!(app.selected, Some(33));

    let _ = app.select_with_modifiers(11, true, false);
    assert_eq!(app.selected_handles(), vec![11, 22]);
    assert_eq!(app.range_anchor(), Some(22));
}

#[test]
fn ctrl_shift_click_adds_the_range_to_existing_selection() {
    let mut app = range_app();
    let _ = app.select_with_modifiers(11, false, true);
    let _ = app.select_with_modifiers(44, true, true);
    assert_eq!(app.selected_handles(), vec![11, 22, 33, 44]);
    let _ = app.select_with_modifiers(33, true, true);
    assert_eq!(app.selected_handles(), vec![11, 22]);
}

#[test]
fn shift_arrows_extend_by_filtered_order_and_keep_anchor() {
    let mut app = range_app();
    app.query = "A".into();
    let _ = app.select_with_modifiers(11, false, false);
    let _ = app.extend_selection(true, false);
    assert_eq!(app.selected, Some(11));
    app.query.clear();

    let _ = app.select_with_modifiers(22, false, false);
    let _ = app.extend_selection(true, false);
    assert_eq!(app.selected_handles(), vec![22, 33]);
    let _ = app.extend_selection(true, false);
    assert_eq!(app.selected_handles(), vec![22, 33, 44]);
    let _ = app.extend_selection(false, false);
    assert_eq!(app.selected_handles(), vec![22, 33]);
    assert_eq!(app.selected, Some(33));
}

#[test]
fn stale_anchor_and_filtered_rows_fall_back_to_current_row() {
    let mut app = range_app();
    let _ = app.select_with_modifiers(22, false, false);
    app.windows.retain(|win| win.hwnd != 22);
    let _ = app.extend_selection(true, false);
    assert_eq!(app.selected_handles(), vec![33]);
    assert_eq!(app.range_anchor(), Some(33));
}

#[test]
fn shift_shortcuts_are_routed_without_stealing_plain_arrows() {
    let down = Key::Named(Named::ArrowDown);
    assert_eq!(
        shortcuts::shortcut(&down, Modifiers::SHIFT, false, false),
        Some(shortcuts::Shortcut::ExtendNext)
    );
    assert_eq!(
        shortcuts::shortcut(&down, Modifiers::SHIFT, true, false),
        None
    );
    assert_eq!(
        shortcuts::shortcut(&down, Modifiers::CTRL | Modifiers::SHIFT, false, false),
        Some(shortcuts::Shortcut::ExtendNext)
    );
    assert_eq!(
        shortcuts::shortcut(&down, Modifiers::empty(), false, false),
        Some(shortcuts::Shortcut::Next)
    );
    assert_eq!(
        key_event(down.clone(), Modifiers::SHIFT),
        iced::Event::Keyboard(iced::keyboard::Event::KeyPressed {
            key: down.clone(),
            modified_key: down,
            physical_key: iced::keyboard::key::Physical::Unidentified(
                iced::keyboard::key::NativeCode::Unidentified,
            ),
            location: iced::keyboard::Location::Standard,
            modifiers: Modifiers::SHIFT,
            text: None,
            repeat: false,
        })
    );
}
