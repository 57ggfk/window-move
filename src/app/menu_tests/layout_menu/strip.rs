use super::*;

fn strip_point(app: &App, slot: i32) -> Point {
    use crate::layout::strip::{LABEL, SLOT};
    let bounds = app.layout_strips()[0].bounds;
    Point::new(
        (bounds.left + LABEL + SLOT * slot + SLOT / 2) as f32,
        (bounds.top + 19) as f32,
    )
}

#[test]
fn minimized_strip_scroll_retargets_menu_and_preserves_same_app_selection() {
    let mut app = layout();
    app.screens[1].rect.left += 960;
    app.screens[1].rect.right += 960;
    app.windows = long_list().windows;
    for win in &mut app.windows {
        win.state = WindowState::Minimized;
    }
    let mut cache = Cache::default();
    let first = strip_point(&app, 0);
    let second = strip_point(&app, 1);
    let release = iced::Event::Mouse(mouse::Event::ButtonReleased(Button::Left));
    send(
        &mut app,
        &mut cache,
        first,
        &[press(Button::Left), release.clone()],
    );
    assert_eq!(app.selected, Some(11));
    send(
        &mut app,
        &mut cache,
        second,
        &[
            iced::Event::Keyboard(iced::keyboard::Event::ModifiersChanged(
                iced::keyboard::Modifiers::CTRL,
            )),
            press(Button::Left),
            release,
            iced::Event::Keyboard(iced::keyboard::Event::ModifiersChanged(
                iced::keyboard::Modifiers::empty(),
            )),
        ],
    );
    assert_eq!(app.selected_handles(), [11, 22]);
    send(&mut app, &mut cache, first, &[press(Button::Right)]);
    assert!(app.menu.state.is_open_on(&app.windows[0].target()));
    let stale = activate(&app, Command::Action(WindowAction::Restore));
    // The popup owns wheel events over its own items. Scroll the exposed row.
    assert!(app.layout_strips()[0].overflow > 0);
    let label = Point::new(first.x - 60., first.y);
    send(&mut app, &mut cache, label, &[wheel(-40.)]);
    assert!(!app.menu.state.is_open());
    assert_eq!(app.layout_scroll, 0);
    send(&mut app, &mut cache, first, &[press(Button::Right)]);
    assert_eq!(app.menu.state.position(), Some(first));
    let _ = app.update(stale);
    assert!(app.menu.state.is_open_on(&app.windows[1].target()));
    send(
        &mut app,
        &mut cache,
        first,
        &[key_event(iced::keyboard::key::Named::Escape)],
    );
    assert!(!app.menu.state.is_open());
    send(&mut app, &mut cache, first, &[press(Button::Right)]);
    assert_eq!(app.selected, Some(22));
    let _ = app.sync_window(
        11,
        Some(WindowPlacement {
            rect: app.windows[0].rect,
            state: WindowState::Normal,
            monitor: 1,
            topmost: false,
        }),
    );
    assert!(!app.menu.state.is_open());
    assert_eq!(app.window_groups()[0].1.len(), 14);
    let _ = app.update(Message::Query("Fixture 22".into()));
    assert_eq!(app.window_groups()[0].1.len(), 1);
    assert_eq!(app.selected, Some(22));
}

#[test]
fn minimized_strip_reveals_searched_items_and_cancels_on_view_change() {
    let mut app = layout();
    app.screens[1].rect.left += 960;
    app.screens[1].rect.right += 960;
    app.windows = long_list().windows;
    for win in &mut app.windows {
        win.state = WindowState::Minimized;
        win.title = format!("Fixture {}", win.hwnd);
    }
    let start = strip_point(&app, 0);
    let old = Message::StripPress(app.windows[0].target(), start);
    let _ = app.update(Message::Query("Fixture 44".into()));
    assert_eq!(app.layout_strips()[0].visible().last(), Some(&13));
    let _ = app.update(old);
    assert!(app.drag.is_none());
    let mut cache = Cache::default();
    send(&mut app, &mut cache, start, &[press(Button::Left)]);
    assert!(app.drag.is_some());
    let _ = app.update(Message::ViewChanged(toggle_group::Event::Toggle(
        ViewMode::List,
    )));
    assert!(app.drag.is_none());
    assert_eq!(app.window_groups()[0].1.len(), 1);
    let _ = app.update(Message::Query(String::new()));
    app.select_window(44, false);
    let _ = app.update(Message::ViewChanged(toggle_group::Event::Toggle(
        ViewMode::Layout,
    )));
    assert_eq!(app.layout_strips()[0].visible().last(), Some(&13));
    let _ = app.update(Message::LayoutResized(Size::new(260., 240.)));
    assert_eq!(app.layout_strips()[0].visible().last(), Some(&13));
    let _ = app.sync_window(44, None);
    assert!(app.selected.is_none());
    assert_eq!(app.layout_strips()[0].visible().last(), Some(&12));
}

#[test]
fn minimized_strip_cancel_does_not_move_and_empty_target_preserves_layout() {
    let mut app = layout();
    app.screens[1].rect.left += 960;
    app.screens[1].rect.right += 960;
    app.windows[0].state = WindowState::Minimized;
    let original = app.layout_geo().0.screen_rects;
    let mut cache = Cache::default();
    let start = strip_point(&app, 0);
    let movement = Point::new(600., 70.);
    for end in [
        key_event(iced::keyboard::key::Named::Escape),
        iced::Event::Mouse(mouse::Event::ButtonReleased(Button::Left)),
        iced::Event::Window(iced::window::Event::Unfocused),
    ] {
        send(&mut app, &mut cache, start, &[press(Button::Left)]);
        send(
            &mut app,
            &mut cache,
            movement,
            &[iced::Event::Mouse(mouse::Event::CursorMoved {
                position: movement,
            })],
        );
        assert_eq!(app.layout_geo().0.screen_rects, original);
        assert!(app.layout_strips()[1].items.is_empty());
        send(&mut app, &mut cache, Point::new(5., 1.), &[end]);
        assert!(app.drag.is_none() && app.last_move.is_none());
        assert_eq!(app.layout_strips().len(), 1);
        assert_eq!(app.windows[0].state, WindowState::Minimized);
    }
}

#[test]
#[ignore = "requires a private Windows desktop with disposable fixtures"]
fn desktop_minimized_strip_scroll_menu_excludes_and_rechecks_targets() {
    let (mut app, handles) = desktop_list::<16>();
    app.view
        .group
        .update(toggle_group::Event::Toggle(ViewMode::Layout));
    app.layout_viewport = Size::new(480., 440.);
    let mut cache = Cache::default();
    for &hwnd in &handles {
        win32::apply_window_action(hwnd, WindowAction::Minimize).unwrap();
        let _ = app.sync_window(hwnd, win32::window_placement(hwnd));
    }
    assert!(app.layout_strips()[0].overflow > 0);
    let first = strip_point(&app, 0);
    send(&mut app, &mut cache, first, &[press(Button::Right)]);
    let stale = activate(&app, Command::Action(WindowAction::Restore));
    let scroll = iced::Event::Mouse(mouse::Event::WheelScrolled {
        delta: mouse::ScrollDelta::Lines { x: -1., y: 0. },
    });
    send(
        &mut app,
        &mut cache,
        Point::new(first.x - 60., first.y),
        &[scroll],
    );
    send(&mut app, &mut cache, first, &[press(Button::Right)]);
    let _ = app.update(stale);
    assert!(app.menu.state.is_open_on(&app.windows[1].target()));
    let restore = activate(&app, Command::Action(WindowAction::Restore));
    let _ = app.update(restore);
    assert_eq!(app.windows[1].state, WindowState::Normal);
    for (index, &hwnd) in handles.iter().enumerate() {
        let state = win32::window_placement(hwnd).unwrap().state;
        assert_eq!(state == WindowState::Normal, index == 1);
    }
    app.exclude_rules = crate::exclusion::parse_rules("title:MenuFixture2");
    app.refresh();
    app.windows.retain(|win| win.pid == std::process::id());
    app.previews.retain_windows(&app.windows);
    assert_eq!(app.selected, Some(handles[1]));
    assert!(!app.windows.iter().any(|win| win.hwnd == handles[2]));
    assert!(!app.previews.requests.contains_key(&handles[2]));
    assert_eq!(app.layout_strips()[0].items.len(), 14);
    app.privacy_mode = PrivacyMode::Hidden;
    let _ = app.capture_previews();
    assert!(app.previews.frames.is_empty());
    assert!(app
        .previews
        .requests
        .values()
        .all(|r| r.source == preview::Source::Icon));
    send(&mut app, &mut cache, first, &[press(Button::Right)]);
    let stale = activate(&app, Command::Action(WindowAction::Restore));
    let removed = app.menu.state.target().unwrap().hwnd;
    destroy_fixture(removed);
    let _ = app.update(stale);
    assert!(!app.menu.state.is_open());
    assert!(app.selected.is_none());
    for hwnd in handles.into_iter().filter(|&hwnd| hwnd != removed) {
        destroy_fixture(hwnd);
    }
}

#[test]
#[ignore = "requires a private Windows desktop with disposable fixtures"]
fn desktop_minimized_strip_drag_restores_at_release_and_undo_reminimizes() {
    let (mut app, [hwnd, other]) = desktop_list();
    app.view
        .group
        .update(toggle_group::Event::Toggle(ViewMode::Layout));
    app.layout_viewport = SIZE;
    let untouched = win32::window_placement(other);
    let mut cache = Cache::default();
    let target = app.windows[0].target();
    win32::apply_window_action(hwnd, WindowAction::Minimize).unwrap();
    let original = win32::window_placement(hwnd).unwrap();
    let _ = app.sync_window(hwnd, Some(original));
    let start = strip_point(&app, 0);
    let release = iced::Event::Mouse(mouse::Event::ButtonReleased(Button::Left));
    let screen = app.windows[0].screen;
    let geo = app.layout_geo().0;
    let rect = geo.screen_rects[screen];
    let destination = Point::new(
        ((rect.left + rect.right) / 2) as f32,
        ((rect.top + rect.bottom) / 2) as f32,
    );
    send(&mut app, &mut cache, start, &[press(Button::Left)]);
    send(
        &mut app,
        &mut cache,
        destination,
        &[iced::Event::Mouse(mouse::Event::CursorMoved {
            position: destination,
        })],
    );
    assert_eq!(win32::window_placement(hwnd), Some(original));
    send(&mut app, &mut cache, destination, &[release]);
    let restored = win32::window_placement(hwnd).unwrap();
    println!(
        "Minimized {original:?} restored {restored:?}, {}",
        app.status
    );
    assert_eq!(restored.state, WindowState::Normal);
    let (x, y) = geo.screen_point(screen, destination.x, destination.y);
    assert_eq!(restored.rect.left, x - original.rect.width() / 2);
    assert_eq!(restored.rect.top, y - original.rect.height() / 2);
    assert!(app.layout_strips().is_empty());
    let _ = app.update(Message::UndoMove);
    assert_eq!(win32::window_placement(hwnd), Some(original));
    let before = win32::capture_position(target, &app.screens).unwrap();
    let to = app
        .screens
        .iter()
        .find(|s| s.monitor != original.monitor)
        .unwrap_or(&app.screens[screen])
        .target();
    let kept = win32::move_minimized(before, &app.screens, to, None).unwrap();
    println!("Row placement {kept:?}");
    assert_eq!(kept.state, WindowState::Minimized);
    assert_eq!(kept.monitor, to.monitor);
    assert_ne!(kept.rect, original.rect);
    assert_eq!(
        win32::restore_position(before, &app.screens).unwrap(),
        original
    );
    assert!(win32::move_minimized(before, &[], to, None).is_err());
    assert_eq!(win32::window_placement(hwnd), Some(original));
    // Simulate a stale display snapshot at release, then restore the source
    // externally mid-drag. Neither case may write or install an undo entry.
    let origin = strip_point(&app, 0);
    send(&mut app, &mut cache, origin, &[press(Button::Left)]);
    app.screens[screen].dpi += 24;
    let _ = app.update(Message::StripPress(app.windows[0].target(), origin));
    let _ = app.drag_move_live(destination.x, destination.y, app.layout_viewport);
    let _ = app.card_released(destination);
    assert!(app.status == app.tr("batch_screen_invalid") || app.status == app.tr("target_stale"));
    assert_eq!(win32::window_placement(hwnd), Some(original));
    assert!(app.last_move.is_none());
    let origin = strip_point(&app, 0);
    let _ = app.update(Message::StripPress(app.windows[0].target(), origin));
    let _ = app.drag_move_live(destination.x, destination.y, app.layout_viewport);
    win32::apply_window_action(hwnd, WindowAction::Restore).unwrap();
    let external = win32::window_placement(hwnd);
    let _ = app.card_released(destination);
    assert!(app.status == app.tr("target_stale") || app.status == app.tr("batch_screen_invalid"));
    assert_eq!(win32::window_placement(hwnd), external);
    assert!(app.last_move.is_none());
    assert_eq!(win32::window_placement(other), untouched);
    destroy_fixture(hwnd);
    destroy_fixture(other);
}

#[test]
#[ignore = "requires a private Windows desktop with disposable fixtures"]
fn desktop_minimized_strip_maximized_source_and_excluded_undo() {
    let (mut app, [hwnd]) = desktop_list();
    app.view
        .group
        .update(toggle_group::Event::Toggle(ViewMode::Layout));
    app.layout_viewport = SIZE;
    let target = app.windows[0].target();
    win32::apply_window_action(hwnd, WindowAction::Maximize).unwrap();
    win32::apply_window_action(hwnd, WindowAction::Minimize).unwrap();
    let original = win32::window_placement(hwnd).unwrap();
    let _ = app.sync_window(hwnd, Some(original));
    let mut cache = Cache::default();
    let release = iced::Event::Mouse(mouse::Event::ButtonReleased(Button::Left));
    let point = Point::new(310., 210.);
    for exclude in [false, true] {
        let origin = strip_point(&app, 0);
        send(&mut app, &mut cache, origin, &[press(Button::Left)]);
        send(&mut app, &mut cache, point, std::slice::from_ref(&release));
        let restored = win32::window_placement(hwnd).unwrap();
        assert_eq!(restored.state, WindowState::Normal, "{}", app.status);
        assert!(app.last_move.is_some());
        if exclude {
            app.exclude_rules = crate::exclusion::parse_rules("title:MenuFixture0");
            app.refresh();
            assert!(!app.windows.iter().any(|win| win.target() == target));
            assert!(app.last_move.is_none());
        }
        let _ = app.update(Message::UndoMove);
        let expected = if exclude { restored } else { original };
        assert_eq!(win32::window_placement(hwnd), Some(expected));
    }
    destroy_fixture(hwnd);
}
