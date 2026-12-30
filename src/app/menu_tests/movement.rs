use super::*;
use crate::app::commands::screen_at_cursor;
use crate::app::shortcuts::Shortcut;
use crate::win32::cursor_position;

#[test]
fn saved_screen_tracks_reordering_and_rejects_disconnection_or_changes() {
    let mut app = sample();
    app.screens[0].rect.left = -960;
    app.screens[0].rect.right = 0;
    let (index, destination) = screen_at_cursor(&app.screens, (-1, 100)).unwrap();
    assert_eq!(index, 0);
    assert_eq!(screen_at_cursor(&app.screens, (0, 100)).unwrap().0, 1);
    assert_eq!(screen_at_cursor(&app.screens, (960, 100)), None);
    app.screens.swap(0, 1);
    assert_eq!(destination.index_in(&app.screens), Some(1));
    assert_eq!(destination.index_in(&app.screens[..1]), None);
    app.screens[1].dpi += 24;
    assert_eq!(destination.index_in(&app.screens), None);
}

#[test]
#[ignore = "requires a private Windows desktop with disposable fixtures"]
fn desktop_recorder_consumes_own_and_other_registered_keys_without_actions() {
    use crate::app::recorder::{Action, Control, Event};
    use crate::global_hotkey::HotKey;
    let _settings = IsolatedSettings::new();
    let guard = win32::GlobalHotKey::new().unwrap();
    assert!(guard.is_primary());
    let (mut app, [manager, other]) = desktop_list();
    app.settings = Some(view::Section::ForegroundHotKey);
    app.manager_hwnd = manager;
    app.configured = [
        HotKey::parse("ctrl+shift+win+f8"),
        HotKey::parse("ctrl+alt+f9"),
        HotKey::parse("ctrl+alt+f10"),
    ];
    let initial = crate::settings::Settings {
        toggle: app.configured[0],
        move_foreground: app.configured[1],
        hide_foreground: app.configured[2],
        ..Default::default()
    };
    crate::settings::save(&initial).unwrap();
    app.register_hotkeys(guard.hwnd());
    assert_eq!(app.hotkeys.keys(), app.configured);
    win32::minimize_manager(manager).unwrap();
    let before = [manager, other].map(win32::window_placement);
    let begin = Message::Recorder(Event::Activate(Control::Record(Action::Toggle)));
    let stale = Message::GlobalHotKey(HotKeyEvent::Pressed {
        generation: app.hotkeys.generation(),
        id: app.hotkeys.toggle.unwrap().registration_id(),
        foreground: None,
        cursor: None,
    });
    for action in Action::ALL {
        let _ = app.update(begin.clone());
        let _ = app.update(stale.clone());
        assert_eq!(app.recording, Some(Action::Toggle));
        let key = app.hotkeys.keys()[action as usize].unwrap();
        let pressed = Message::GlobalHotKey(HotKeyEvent::Pressed {
            generation: app.hotkeys.generation(),
            id: key.registration_id(),
            foreground: None,
            cursor: None,
        });
        let _ = app.update(pressed.clone());
        assert_eq!(app.recording, None);
        assert!(
            app.status.contains(app.tr(action.label())),
            "{}",
            app.status
        );
        assert!(app.status.contains(&key.to_string()));
        let status = app.status.clone();
        let _ = app.update(pressed.clone());
        assert_eq!(app.status, status);
        let _ = app.update(begin.clone());
        let _ = app.update(pressed);
        assert_eq!(app.recording, Some(Action::Toggle));
        let _ = app.update(Message::Recorder(Event::Cancel));
        assert_eq!(app.hotkeys.keys(), app.configured);
        assert_eq!(crate::settings::load(), initial);
        assert_eq!([manager, other].map(win32::window_placement), before);
    }
    let _ = app.update(begin);
    let _ = app.update(Message::GlobalHotKey(HotKeyEvent::Show));
    assert_eq!(
        win32::window_placement(manager).unwrap().state,
        WindowState::Normal
    );
    destroy_fixture(other);
    destroy_fixture(manager);
}

#[test]
#[ignore = "requires a private Windows desktop with disposable fixtures"]
fn desktop_tray_and_repeat_launch_restore_the_manager_only() {
    let (mut app, [manager, other]) = desktop_list();
    app.manager_window_id = Some(iced::window::Id::unique());
    app.manager_hwnd = manager;
    let before = win32::window_placement(manager).unwrap();
    let untouched = win32::window_placement(other);
    for event in [
        Message::Tray(win32::tray::TrayEvent::Show),
        Message::GlobalHotKey(HotKeyEvent::Show),
    ] {
        win32::minimize_manager(manager).unwrap();
        assert_eq!(
            win32::window_placement(manager).unwrap().state,
            WindowState::Minimized
        );
        let _ = app.update(event.clone());
        let restored = win32::window_placement(manager).unwrap();
        assert_eq!(restored.state, WindowState::Normal);
        assert_eq!(restored.rect.width(), before.rect.width());
        assert_eq!(restored.rect.height(), before.rect.height());
        let _ = app.update(event);
        assert_eq!(win32::window_placement(manager), Some(restored));
        assert_eq!(win32::window_placement(other), untouched);
    }
    destroy_fixture(other);
    destroy_fixture(manager);
}

#[test]
#[ignore = "requires a private Windows desktop with disposable fixtures"]
fn desktop_undo_restores_native_position_and_state() {
    let (mut app, [first, second]) = desktop_list();
    let target = app.windows[1].target();
    let other_before = win32::window_placement(first).unwrap();
    app.selected = Some(second);
    for action in [
        WindowAction::Restore,
        WindowAction::Maximize,
        WindowAction::Minimize,
        WindowAction::Restore,
    ] {
        win32::apply_window_action(second, action).unwrap();
        let original = win32::window_placement(second).unwrap();
        let _ = app.update(Message::Run(target, Command::Center));
        assert!(app.status.starts_with("已移动"), "{}", app.status);
        assert_ne!(win32::window_placement(second), Some(original));
        let mut disconnected = app.screens.clone();
        disconnected.retain(|screen| screen.monitor != original.monitor);
        let saved = app.last_move.as_ref().unwrap().entries[0].1;
        let moved = win32::window_placement(second).unwrap();
        assert!(win32::restore_position(saved, &disconnected).is_err());
        assert_eq!(win32::window_placement(second), Some(moved));
        let _ = app.update(Message::Run(target, Command::Center));
        let _ = app.update(Message::UndoMove);
        assert_eq!(app.status, "已撤销上次移动");
        assert_eq!(win32::window_placement(second), Some(original));
        assert!(app.last_move.is_none());
        assert_eq!(win32::window_placement(first), Some(other_before));
    }

    let _ = app.update(Message::Run(target, Command::Center));
    assert!(app.last_move.is_some());
    destroy_fixture(second);
    let _ = app.update(Message::UndoMove);
    assert!(app.status.contains("目标窗口已失效"));
    assert!(app.last_move.is_none());
    assert_eq!(win32::window_placement(first), Some(other_before));
    destroy_fixture(first);
}

#[test]
#[ignore = "requires a private Windows desktop with disposable fixtures"]
fn desktop_undo_returns_a_drag_to_its_start() {
    let (mut app, [hwnd]) = desktop_list();
    let original = win32::window_placement(hwnd).unwrap();
    let viewport = Size::new(840.0, 600.0);
    app.layout_viewport = viewport;
    let card = crate::layout::layout_card_rect(&app.windows[0], &app.layout_geo().0);
    let x = (card.left + card.width() / 2) as f32;
    let y = (card.top + card.height() / 2) as f32;
    app.drag_start(hwnd, x, y, viewport);
    for offset in [2.0, 12.0, 36.0] {
        let _ = app.drag_move_live(x + offset, y, viewport);
        assert!(app.last_move.is_none());
    }
    let _ = app.drag_end();
    assert_ne!(win32::window_placement(hwnd), Some(original));
    assert!(app.last_move.is_some());
    let _ = app.undo_move();
    assert_eq!(app.status, "已撤销上次移动");
    assert_eq!(win32::window_placement(hwnd), Some(original));
    assert!(app.last_move.is_none());
    destroy_fixture(hwnd);
}

#[test]
#[ignore = "requires a private Windows desktop with disposable fixtures"]
fn desktop_move_to_cursor_uses_the_pointer_screen() {
    #[link(name = "user32")]
    extern "system" {
        fn SetCursorPos(x: i32, y: i32) -> i32;
    }
    let (mut app, [hwnd]) = desktop_list();
    let before = win32::window_placement(hwnd).unwrap();
    let origin = cursor_position().unwrap();
    let screen = &app.screens[0];
    let destination = screen.target();
    let point = (
        screen.rect.left + screen.rect.width() / 2,
        screen.rect.top + screen.rect.height() / 2,
    );
    assert_ne!(
        unsafe { SetCursorPos(point.0, point.1) },
        0,
        "SetCursorPos failed"
    );
    assert_eq!(cursor_position().unwrap(), point, "cursor did not move");
    app.selected = Some(hwnd);
    let _ = app.handle_shortcut(Shortcut::MoveToCursor, true);
    let moved = win32::window_placement(hwnd).unwrap();
    assert!(
        app.status.starts_with("已移动"),
        "status={} before={before:?} moved={moved:?} cursor={:?}",
        app.status,
        cursor_position()
    );
    assert_eq!(moved.monitor, destination.monitor);
    assert_ne!(moved.rect, before.rect);
    assert!(app.last_move.is_some());
    let _ = app.update(Message::UndoMove);
    assert_eq!(app.status, "已撤销上次移动");
    assert_eq!(win32::window_placement(hwnd), Some(before));
    assert_ne!(unsafe { SetCursorPos(origin.0, origin.1) }, 0);
    destroy_fixture(hwnd);
}

#[test]
#[ignore = "requires a private Windows desktop with disposable fixtures"]
fn desktop_maximized_drag_undo_restores_state_and_position() {
    let (mut app, [hwnd]) = desktop_list();
    win32::apply_window_action(hwnd, WindowAction::Maximize).unwrap();
    let original = win32::window_placement(hwnd).unwrap();
    assert_eq!(original.state, WindowState::Maximized);
    let _ = app.sync_window(hwnd, Some(original));
    let viewport = Size::new(840.0, 600.0);
    app.layout_viewport = viewport;
    let card = crate::layout::layout_card_rect(&app.windows[0], &app.layout_geo().0);
    let x = (card.left + card.width() / 2) as f32;
    let y = (card.top + card.height() / 2) as f32;
    app.drag_start(hwnd, x, y, viewport);
    for offset in [2.0, 12.0, 36.0] {
        let _ = app.drag_move_live(x + offset, y, viewport);
        assert!(app.last_move.is_none());
    }
    let _ = app.drag_end();
    let moved = win32::window_placement(hwnd).unwrap();
    assert_eq!(moved.state, WindowState::Normal);
    assert_ne!(moved, original);
    assert!(app.last_move.is_some());
    let _ = app.undo_move();
    assert_eq!(app.status, "已撤销上次移动");
    assert_eq!(win32::window_placement(hwnd), Some(original));
    assert!(app.last_move.is_none());
    destroy_fixture(hwnd);
}
