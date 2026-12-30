use super::*;
use crate::model::{Rect, WindowState};
use crate::win32::{self, enumerate_screens, enumerate_windows};
use iced::keyboard::{key::Named, Key, Modifiers};
use shortcuts::{reveal_offset, shortcut, Shortcut};

fn sample() -> App {
    let windows = [(1, 0, "hit"), (2, 1, "hit"), (3, 0, "hit"), (4, 1, "other")]
        .into_iter()
        .map(|(hwnd, screen, title)| WindowInfo {
            hwnd,
            pid: 0,
            title: title.into(),
            program: "fixture".into(),
            screen,
            rect: Rect {
                left: 0,
                top: 0,
                right: 600,
                bottom: 400,
            },
            state: WindowState::Normal,
            topmost: false,
        })
        .collect();
    App {
        windows,
        query: "hit".into(),
        ..App::default()
    }
}

#[test]
fn only_unmodified_non_repeated_keys_reach_the_list() {
    let enter = Key::Named(Named::Enter);
    let none = Modifiers::empty();
    let undo = Key::Character("z".into());
    let move_cursor = Key::Character("M".into());
    assert_eq!(
        shortcut(&undo, Modifiers::CTRL, false, false),
        Some(Shortcut::UndoMove)
    );
    assert_eq!(shortcut(&undo, Modifiers::CTRL, true, false), None);
    assert_eq!(shortcut(&undo, Modifiers::CTRL, false, true), None);
    assert_eq!(
        shortcut(
            &move_cursor,
            Modifiers::CTRL | Modifiers::SHIFT,
            false,
            false
        ),
        Some(Shortcut::MoveToCursor)
    );
    assert_eq!(
        shortcut(&enter, none, false, false),
        Some(Shortcut::Activate)
    );
    assert_eq!(shortcut(&enter, none, false, true), None);
    assert_eq!(shortcut(&enter, none, true, false), None);
    assert_eq!(shortcut(&enter, Modifiers::SHIFT, false, false), None);
    let find = Key::Character("f".into());
    assert_eq!(
        shortcut(&find, Modifiers::CTRL, false, false),
        Some(Shortcut::Find)
    );
    assert_eq!(
        shortcut(&find, Modifiers::CTRL | Modifiers::ALT, false, false),
        None
    );
    assert_eq!(
        shortcut(&Key::Named(Named::Escape), none, false, true),
        Some(Shortcut::Escape)
    );
}

#[test]
fn selection_follows_filtered_group_order_and_stops_at_ends() {
    let mut app = sample();
    for (down, expected) in [
        (true, 1),
        (true, 3),
        (true, 2),
        (true, 2),
        (false, 3),
        (false, 1),
        (false, 1),
    ] {
        let _ = app.navigate(down);
        assert_eq!(app.selected, Some(expected));
    }
    app.selected = Some(4);
    let _ = app.navigate(false);
    assert_eq!(app.selected, Some(2));
    app.query = "absent".into();
    let _ = app.navigate(true);
    assert!(app.visible_target().is_none());
}

#[test]
fn composition_focus_and_hidden_selection_block_actions() {
    let mut app = sample();
    app.selected = Some(4);
    assert!(app.visible_target().is_none());
    let _ = app.handle_shortcut(Shortcut::Escape, false);
    assert_eq!(app.query, "hit");
    app.composing = true;
    let _ = app.handle_shortcut(Shortcut::Escape, true);
    let _ = app.handle_shortcut(Shortcut::Next, true);
    assert_eq!(app.query, "hit");
    assert_eq!(app.selected, Some(4));
    app.composing = false;
    let _ = app.handle_shortcut(Shortcut::Activate, true);
    assert_eq!(app.selected, Some(4));
    let _ = app.handle_shortcut(Shortcut::Escape, true);
    assert!(app.query.is_empty());
    let _ = app.handle_shortcut(Shortcut::Activate, true);
    assert!(app.selected.is_none());
    assert_eq!(app.status, app.tr("target_stale"));
}

#[test]
fn reveal_variable_height_rows_minimally() {
    assert_eq!(reveal_offset(20., 80., 40., 120.), 20.);
    assert_eq!(reveal_offset(20., 80., 25., 65.), 20.);
    assert_eq!(reveal_offset(100., 40., 25., 65.), 75.);
    assert_eq!(reveal_offset(100., 100., 25., 65.), 100.);
}

#[test]
fn ime_session_spans_empty_preedit_and_commit() {
    use iced::advanced::input_method::Event as Ime;
    let mut app = sample();
    for event in [
        Ime::Opened,
        Ime::Preedit("拼".into(), None),
        Ime::Preedit(String::new(), None),
        Ime::Commit("拼".into()),
    ] {
        if let Some(active) = shortcuts::composition(&iced::Event::InputMethod(event)) {
            let _ = app.update(Message::Composing(active));
        }
        assert!(app.composing);
    }
    let active = shortcuts::composition(&iced::Event::InputMethod(Ime::Closed)).unwrap();
    let _ = app.update(Message::Composing(active));
    assert!(!app.composing);
}

#[test]
fn list_widget_scrolls_to_last_then_first_card() {
    use iced::advanced::{
        layout::Limits,
        widget::{operation::Outcome, Operation, Tree},
        Layout,
    };
    let app = sample();
    let renderer = iced::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.));
    let mut list = app.list_view();
    let mut tree = Tree::new(list.as_widget());
    let root = list.as_widget_mut().layout(
        &mut tree,
        &renderer,
        &Limits::new(Size::ZERO, Size::new(350., 125.)),
    );
    let mut operate = |operation: &mut dyn Operation| {
        list.as_widget_mut()
            .operate(&mut tree, Layout::new(&root), &renderer, operation)
    };
    for hwnd in [2, 1] {
        let mut reveal = shortcuts::Reveal::new(hwnd);
        operate(&mut reveal);
        let Outcome::Chain(mut scroll) = Operation::<()>::finish(&reveal) else {
            panic!("card missing")
        };
        operate(scroll.as_mut());
        let mut check = shortcuts::Reveal::new(hwnd);
        operate(&mut check);
        assert!(check.is_visible());
    }
}

#[test]
fn search_consumes_enter_and_passes_arrows_to_navigation() {
    use iced::advanced::{
        clipboard,
        layout::Limits,
        mouse,
        widget::{operation::focusable, Tree},
        Layout, Shell,
    };
    use iced::keyboard::{self, key};
    let app = sample();
    let renderer = iced::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.));
    let mut view = app.view();
    let mut tree = Tree::new(view.as_widget());
    let root = view.as_widget_mut().layout(
        &mut tree,
        &renderer,
        &Limits::new(Size::ZERO, Size::new(1080., 760.)),
    );
    let layout = Layout::new(&root);
    view.as_widget_mut().operate(
        &mut tree,
        layout,
        &renderer,
        &mut focusable::focus(shortcuts::SEARCH.into()),
    );
    for (pressed, modifiers, expected) in [
        (Key::Character("z".into()), Modifiers::CTRL, None),
        (Key::Named(Named::Enter), Modifiers::empty(), None),
        (
            Key::Named(Named::ArrowDown),
            Modifiers::empty(),
            Some(Shortcut::Next),
        ),
        (
            Key::Named(Named::Escape),
            Modifiers::empty(),
            Some(Shortcut::Escape),
        ),
        (
            Key::Named(Named::Enter),
            Modifiers::empty(),
            Some(Shortcut::Activate),
        ),
        (
            Key::Character("z".into()),
            Modifiers::CTRL,
            Some(Shortcut::UndoMove),
        ),
    ] {
        let event = iced::Event::Keyboard(keyboard::Event::KeyPressed {
            key: pressed.clone(),
            modified_key: pressed.clone(),
            physical_key: key::Physical::Unidentified(key::NativeCode::Unidentified),
            location: keyboard::Location::Standard,
            modifiers,
            text: None,
            repeat: false,
        });
        let mut messages = Vec::new();
        let mut shell = Shell::new(&mut messages);
        view.as_widget_mut().update(
            &mut tree,
            &event,
            layout,
            mouse::Cursor::Unavailable,
            &renderer,
            &mut clipboard::Null,
            &mut shell,
            &root.bounds(),
        );
        let command = messages.iter().find_map(|msg| match msg {
            Message::Shortcut(key) => Some(*key),
            _ => None,
        });
        assert_eq!(command, expected);
        if pressed == Key::Named(Named::Enter) && expected.is_none() {
            assert!(matches!(messages.as_slice(), [Message::SearchSubmitted]));
        }
    }
}

#[test]
fn shortcut_settings_editor_keeps_focus_and_blocks_window_shortcuts() {
    use iced::advanced::{
        clipboard,
        layout::Limits,
        mouse,
        widget::{operation::focusable, Tree},
        Layout, Shell,
    };
    use iced::keyboard::{self, key};
    let mut app = sample();
    app.settings = Some(view::Section::ForegroundHotKey);
    let renderer = iced::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.));
    let mut view = app.view();
    let mut tree = Tree::new(view.as_widget());
    let root = view.as_widget_mut().layout(
        &mut tree,
        &renderer,
        &Limits::new(Size::ZERO, Size::new(1080., 760.)),
    );
    let layout = Layout::new(&root);
    for id in [
        "toggle-binding",
        "foreground-binding",
        "hide-foreground-binding",
        "ignore-rules",
    ] {
        view.as_widget_mut().operate(
            &mut tree,
            layout,
            &renderer,
            &mut focusable::focus(id.into()),
        );
        let mut messages = Vec::new();
        for (pressed, modifiers, repeat) in [
            (Key::Character("z".into()), Modifiers::CTRL, false),
            (
                Key::Character("m".into()),
                Modifiers::CTRL | Modifiers::SHIFT,
                false,
            ),
            (Key::Named(Named::ArrowDown), Modifiers::empty(), false),
            (Key::Named(Named::Enter), Modifiers::empty(), true),
            (Key::Named(Named::Enter), Modifiers::empty(), false),
            (Key::Named(Named::Escape), Modifiers::empty(), false),
        ] {
            let event = iced::Event::Keyboard(keyboard::Event::KeyPressed {
                key: pressed.clone(),
                modified_key: pressed,
                physical_key: key::Physical::Unidentified(key::NativeCode::Unidentified),
                location: keyboard::Location::Standard,
                modifiers,
                text: None,
                repeat,
            });
            view.as_widget_mut().update(
                &mut tree,
                &event,
                layout,
                mouse::Cursor::Unavailable,
                &renderer,
                &mut clipboard::Null,
                &mut Shell::new(&mut messages),
                &root.bounds(),
            );
        }
        assert!(
            if id == "ignore-rules" {
                matches!(messages.as_slice(), [Message::SaveIgnoreRules])
            } else {
                matches!(
                    messages.as_slice(),
                    [
                        Message::Recorder(recorder::Event::Activate(_)),
                        Message::Recorder(recorder::Event::Cancel)
                    ]
                )
            },
            "{id} {messages:?}"
        );
    }
}

#[test]
fn layout_arrows_leave_the_current_window_selected() {
    let mut app = sample();
    app.selected = Some(1);
    let _ = app.update(Message::ViewChanged(toggle_group::Event::Toggle(
        ViewMode::Layout,
    )));
    let _ = app.handle_shortcut(Shortcut::Next, true);
    assert_eq!(app.selected, Some(1));
}

#[test]
#[ignore = "requires a private Windows desktop with disposable fixtures"]
fn desktop_enter_keeps_topmost_and_rejects_a_changed_owner() {
    #[link(name = "user32")]
    extern "system" {
        fn CreateWindowExW(
            ex_style: u32,
            class: *const u16,
            title: *const u16,
            style: u32,
            x: i32,
            y: i32,
            width: i32,
            height: i32,
            parent: usize,
            menu: usize,
            instance: usize,
            param: *mut std::ffi::c_void,
        ) -> usize;
        fn DestroyWindow(hwnd: usize) -> i32;
        fn GetForegroundWindow() -> usize;
    }
    let mut app = App {
        language: Language::ZhCn,
        screens: enumerate_screens().unwrap(),
        ..App::default()
    };
    let hwnd = {
        let name = "ShortcutFixture";
        let class: Vec<_> = "STATIC\0".encode_utf16().collect();
        let title: Vec<_> = name.encode_utf16().chain([0]).collect();
        let hwnd = unsafe {
            CreateWindowExW(
                0,
                class.as_ptr(),
                title.as_ptr(),
                0x10cf0000,
                64,
                64,
                480,
                320,
                0,
                0,
                0,
                std::ptr::null_mut(),
            )
        };
        assert_ne!(hwnd, 0);
        let win = enumerate_windows(0, &app.screens)
            .into_iter()
            .find(|w| w.hwnd == hwnd)
            .unwrap();
        assert_eq!(win.pid, std::process::id());
        app.windows.push(win);
        hwnd
    };

    let before = win32::window_placement(hwnd).unwrap();
    assert!(!before.topmost);
    let _ = app.handle_shortcut(Shortcut::Next, true);
    assert_eq!(app.selected, Some(hwnd));
    let _ = app.handle_shortcut(Shortcut::Activate, true);
    let foreground = unsafe { GetForegroundWindow() };
    let after = win32::window_placement(hwnd).unwrap();
    println!(
        "foreground={foreground} target={hwnd} topmost={} status={}",
        after.topmost, app.status
    );
    assert_eq!(before, after);
    if foreground != hwnd {
        assert!(app.status.contains("拒绝激活"));
    }
    app.windows[0].pid += 1;
    let _ = app.handle_shortcut(Shortcut::Activate, true);
    assert!(app.status.contains("失效"));
    assert_eq!(app.selected, None);
    assert_eq!(win32::window_placement(hwnd).unwrap(), before);
    assert_ne!(unsafe { DestroyWindow(hwnd) }, 0);
}
