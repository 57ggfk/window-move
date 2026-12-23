use super::*;
use iced::advanced::{clipboard, layout::Limits, mouse, widget::Tree, Layout, Shell};
use iced::mouse::{Button, Event::ButtonPressed};
use win32::WindowState;

fn sample() -> App {
    let rect = Rect {
        left: 0,
        top: 0,
        right: 960,
        bottom: 640,
    };
    let screens = (0..2)
        .map(|i| Screen {
            monitor: i + 1,
            rect,
            primary: i == 0,
            dpi: 96,
        })
        .collect();
    let windows = [11, 22]
        .into_iter()
        .map(|hwnd| WindowInfo {
            hwnd,
            pid: 123,
            title: format!("Fixture {hwnd}"),
            program: "fixture".into(),
            screen: 0,
            rect,
            state: WindowState::Normal,
            topmost: false,
        })
        .collect();
    App {
        screens,
        windows,
        ..App::default()
    }
}

// Route events through the overlay first, as iced does on the desktop.
fn dispatch(app: &mut App, cursor: Point, event: iced::Event) -> bool {
    let mut tree = Tree::empty();
    dispatch_with_tree(app, &mut tree, cursor, event)
}

fn dispatch_with_tree(app: &mut App, tree: &mut Tree, cursor: Point, event: iced::Event) -> bool {
    let renderer = iced::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.0));
    let mut list = app.list_view();
    tree.diff(list.as_widget());
    let size = Size::new(800.0, 560.0);
    let root = list
        .as_widget_mut()
        .layout(tree, &renderer, &Limits::new(Size::ZERO, size));
    let mut messages = Vec::new();
    let mut shell = Shell::new(&mut messages);
    let cursor = mouse::Cursor::Available(cursor);
    let had_menu = if let Some(panel) = list.as_widget_mut().overlay(
        tree,
        Layout::new(&root),
        &renderer,
        &root.bounds(),
        iced::Vector::ZERO,
    ) {
        let mut panel = iced::advanced::overlay::Nested::new(panel);
        let layout = panel.layout(&renderer, size);
        panel.update(
            &event,
            Layout::new(&layout),
            cursor,
            &renderer,
            &mut clipboard::Null,
            &mut shell,
        );
        true
    } else {
        false
    };
    if !shell.is_event_captured() {
        list.as_widget_mut().update(
            tree,
            &event,
            Layout::new(&root),
            cursor,
            &renderer,
            &mut clipboard::Null,
            &mut shell,
            &root.bounds(),
        );
    }
    drop(list);
    for message in messages {
        let _ = app.update(message);
    }
    had_menu
}

fn press_row(app: &mut App, index: usize, button: Button) -> bool {
    let y = 60.0 + 88.0 * index as f32;
    dispatch(
        app,
        Point::new(400.0 - 200.0 * index as f32, y),
        iced::Event::Mouse(ButtonPressed(button)),
    )
}

#[test]
fn scrolled_list_retargets_the_visible_row_and_rejects_a_reordered_choice() {
    let mut app = sample();
    for hwnd in 33..45 {
        app.windows.push(WindowInfo {
            hwnd,
            ..app.windows[0].clone()
        });
    }
    let mut tree = Tree::empty();
    let first = Point::new(400.0, 60.0);
    let scroll = mouse::Event::WheelScrolled {
        delta: mouse::ScrollDelta::Pixels { x: 0.0, y: -88.0 },
    };
    dispatch_with_tree(&mut app, &mut tree, first, iced::Event::Mouse(scroll));
    let click = iced::Event::Mouse(ButtonPressed(Button::Right));
    dispatch_with_tree(&mut app, &mut tree, first, click.clone());
    assert_eq!(app.selected, Some(22));
    assert!(dispatch_with_tree(
        &mut app,
        &mut tree,
        Point::new(120.0, 148.0),
        click
    ));
    assert_eq!(app.selected, Some(33));
    let stale = activate(&app, Command::Action(WindowAction::Maximize));
    app.windows.swap(1, 2);
    let _ = app.update(stale);
    assert!(!app.menu.state.is_open());
    assert_eq!(app.selected, Some(33));
    assert!(app.status.is_empty());
}

#[test]
fn right_click_retargets_the_open_list_menu_and_outside_click_dismisses_it() {
    let mut app = sample();
    assert!(!press_row(&mut app, 0, Button::Left));
    assert_eq!(app.selected, Some(11));
    assert!(!press_row(&mut app, 0, Button::Right));
    assert!(
        press_row(&mut app, 1, Button::Right),
        "missing context menu on A"
    );
    assert_eq!(app.selected, Some(22));
    let outside = Point::new(8.0, 500.0);
    let click = iced::Event::Mouse(ButtonPressed(Button::Left));
    assert!(
        dispatch(&mut app, outside, click.clone()),
        "missing context menu on B"
    );
    assert!(!dispatch(&mut app, outside, click));
    assert_eq!(app.selected, Some(22));
}

fn activate(app: &App, command: Command) -> Message {
    Message::Menu(
        app.menu.generation,
        context_menu::Event::Menu(dropdown_menu::Event::Activate(MenuItem::Command(command))),
    )
}

fn key(app: &mut App, named: iced::keyboard::key::Named) {
    use iced::keyboard::{self, Key};
    let event = keyboard::Event::KeyPressed {
        key: Key::Named(named),
        modified_key: Key::Named(named),
        physical_key: keyboard::key::Physical::Unidentified(
            keyboard::key::NativeCode::Unidentified,
        ),
        location: keyboard::Location::Standard,
        modifiers: keyboard::Modifiers::empty(),
        text: None,
        repeat: false,
    };
    assert!(dispatch(app, Point::ORIGIN, iced::Event::Keyboard(event)));
}

#[test]
fn screen_submenu_tracks_snapshot_and_keyboard_cancel_rejects_late_choices() {
    use iced::keyboard::key::Named;
    let mut app = sample();
    for count in [2, 1, 0] {
        app.screens.truncate(count);
        press_row(&mut app, 0, Button::Right);
        let menu = app.menu.state.menu();
        for i in 0..2 {
            let item = menu.item(MenuItem::Command(Command::MoveToScreen(i)));
            assert_eq!(item.is_some(), i < count);
            if let Some(item) = item {
                assert!(item.label.contains(&format!("屏幕 {}", i + 1)));
            }
        }
        for (label, command) in ACTIONS {
            assert_eq!(menu.item(MenuItem::Command(command)).unwrap().label, label);
        }
        if count > 0 {
            key(&mut app, Named::ArrowDown);
            key(&mut app, Named::ArrowRight);
            assert_eq!(app.menu.state.menu().depth(), 2);
            key(&mut app, Named::Escape);
            assert_eq!(app.menu.state.menu().depth(), 1);
        }
        let stale = activate(&app, Command::Action(WindowAction::Maximize));
        key(&mut app, Named::Escape);
        assert!(!app.menu.state.is_open());
        let _ = app.update(stale);
        assert!(app.status.is_empty());
    }
}

#[test]
fn changing_context_discards_stale_commands_even_after_reopening() {
    for change in [
        Message::Query("Fixture".into()),
        Message::ViewChanged(toggle_group::Event::Toggle(ViewMode::Layout)),
        Message::Select(22),
        Message::Refresh,
    ] {
        let mut app = sample();
        press_row(&mut app, 0, Button::Right);
        let stale = activate(&app, Command::MoveToScreen(0));
        let _ = app.update(change);
        assert!(!app.menu.state.is_open());
        let status = app.status.clone();
        let _ = app.update(stale);
        assert_eq!(app.status, status);
    }
    let mut app = sample();
    press_row(&mut app, 0, Button::Right);
    let stale = activate(&app, Command::Action(WindowAction::Minimize));
    for index in [1, 0] {
        press_row(&mut app, index, Button::Right);
        let _ = app.update(stale.clone());
        assert!(app.menu.state.is_open());
        assert!(app.status.is_empty());
    }
}

#[test]
fn disappearance_and_screen_regrouping_cancel_the_menu() {
    for placement in [
        None,
        Some(WindowPlacement {
            monitor: 2,
            rect: Rect::default(),
            state: WindowState::Normal,
            topmost: false,
        }),
    ] {
        let mut app = sample();
        press_row(&mut app, 0, Button::Right);
        let stale = activate(&app, Command::Action(WindowAction::Restore));
        let _ = app.sync_window(11, placement);
        assert!(!app.menu.state.is_open());
        if placement.is_none() {
            assert_eq!(app.selected, None);
            assert!(app.status.contains("失效"));
        }
        let status = app.status.clone();
        let _ = app.update(stale);
        assert_eq!(app.status, status);
    }
}

#[test]
fn changed_owner_and_missing_handle_fail_visibly() {
    let mut app = sample();
    app.windows[0].hwnd = 0;
    press_row(&mut app, 0, Button::Right);
    let _ = app.update(activate(&app, Command::Action(WindowAction::Maximize)));
    assert!(app.status.contains("失效"));
    assert!(!app.menu.state.is_open());
    let mut app = sample();
    press_row(&mut app, 1, Button::Right);
    let stale = activate(&app, Command::MoveToScreen(0));
    app.windows[1].pid += 1;
    let _ = app.update(stale);
    assert!(app.status.contains("失效"));
    assert_eq!(app.selected, None);
}

#[test]
#[ignore = "requires an interactive Windows desktop"]
fn desktop_menu_targets_only_the_second_fixture() {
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
    }
    let mut app = App {
        screens: enumerate_screens().unwrap(),
        ..App::default()
    };
    let [a, b] = ["MenuFixtureA", "MenuFixtureB"].map(|name| {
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
    });
    let before = win32::window_placement(a).unwrap();
    press_row(&mut app, 0, Button::Right);
    let old = activate(&app, Command::Action(WindowAction::Maximize));
    press_row(&mut app, 1, Button::Right);
    let _ = app.update(old);
    assert_eq!(win32::window_placement(b).unwrap(), before);
    assert_eq!(app.selected, Some(b));
    use iced::keyboard::key::Named;
    key(&mut app, Named::ArrowDown);
    key(&mut app, Named::ArrowRight);
    let destination = app
        .screens
        .iter()
        .position(|s| s.monitor != before.monitor)
        .unwrap_or(0);
    for _ in 0..destination {
        key(&mut app, Named::ArrowDown);
    }
    key(&mut app, Named::Enter);
    let moved = win32::window_placement(b).unwrap();
    assert_ne!(moved.rect, before.rect);
    assert_eq!(moved.monitor, app.screens[destination].monitor);
    assert_eq!(win32::window_placement(a).unwrap(), before);
    // The panel starts at the click point with a 4 px inset and 32 px rows.
    for (row, expected) in [(3, WindowState::Maximized), (5, WindowState::Normal)] {
        press_row(&mut app, 1, Button::Right);
        let point = Point::new(240.0, 148.0 + 20.0 + row as f32 * 32.0);
        assert!(dispatch(
            &mut app,
            point,
            iced::Event::Mouse(ButtonPressed(Button::Left))
        ));
        assert!(!app.menu.state.is_open());
        assert_eq!(win32::window_placement(b).unwrap().state, expected);
        assert_eq!(win32::window_placement(a).unwrap(), before);
    }
    let restored = win32::window_placement(b).unwrap();
    println!(
        "screens={:?}, initial={before:?}, moved={moved:?}, restored={restored:?}",
        app.screens
    );
    press_row(&mut app, 1, Button::Right);
    app.windows[1].pid += 1;
    let wrong_owner = app.windows[1].target();
    let _ = app.update(Message::Run(
        wrong_owner,
        Command::Action(WindowAction::Maximize),
    ));
    assert!(app.status.contains("失效"));
    assert_eq!(win32::window_placement(b).unwrap(), restored);
    app.windows[1].pid = std::process::id();
    press_row(&mut app, 1, Button::Right);
    assert_ne!(unsafe { DestroyWindow(b) }, 0);
    let _ = app.update(activate(&app, Command::Action(WindowAction::Maximize)));
    assert!(app.status.contains("失效"));
    assert_eq!(win32::window_placement(a).unwrap(), before);
    assert_ne!(unsafe { DestroyWindow(a) }, 0);
}
