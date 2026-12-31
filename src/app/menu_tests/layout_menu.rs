use super::*;
use iced_runtime::user_interface::{Cache, UserInterface};

const SIZE: Size = Size::new(800.0, 600.0);

fn layout() -> App {
    let mut app = sample();
    app.view
        .group
        .update(toggle_group::Event::Toggle(ViewMode::Layout));
    app.layout_viewport = SIZE;
    app.windows[0].rect = Rect {
        left: 40,
        top: 80,
        right: 320,
        bottom: 400,
    };
    app.windows[1].rect = Rect {
        left: 200,
        top: 180,
        right: 590,
        bottom: 480,
    };
    app.z_order = vec![app.windows[1].target(), app.windows[0].target()];
    app
}

fn pointer(app: &App, index: usize, x: f32, y: f32) -> Point {
    let (geometry, _) = app.layout_geo();
    let card = crate::layout::layout_card_rect(&app.windows[index], &geometry);
    Point::new(card.left as f32 + x, card.top as f32 + y)
}

pub(super) fn send_messages(
    app: &mut App,
    cache: &mut Cache,
    point: Point,
    events: &[iced::Event],
) -> Vec<Message> {
    let mut renderer = iced::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.0));
    let view = app.route_input(app.layout_view());
    let mut ui = UserInterface::build(
        view,
        app.layout_viewport,
        std::mem::take(cache),
        &mut renderer,
    );
    let mut messages = Vec::new();
    let _ = ui.update(
        events,
        mouse::Cursor::Available(point),
        &mut renderer,
        &mut clipboard::Null,
        &mut messages,
    );
    *cache = ui.into_cache();
    for message in &messages {
        let _ = match message.clone() {
            Message::Shortcut(key) => app.handle_shortcut(key, true),
            other => app.update(other),
        };
    }
    messages
}

fn send(app: &mut App, cache: &mut Cache, point: Point, events: &[iced::Event]) {
    let _ = send_messages(app, cache, point, events);
}

fn press(button: Button) -> iced::Event {
    iced::Event::Mouse(ButtonPressed(button))
}

fn key_event(named: iced::keyboard::key::Named) -> iced::Event {
    use iced::keyboard::{self, Key};
    iced::Event::Keyboard(keyboard::Event::KeyPressed {
        key: Key::Named(named),
        modified_key: Key::Named(named),
        physical_key: keyboard::key::Physical::Unidentified(
            keyboard::key::NativeCode::Unidentified,
        ),
        location: keyboard::Location::Standard,
        modifiers: keyboard::Modifiers::empty(),
        text: None,
        repeat: false,
    })
}

mod scrollbar;
mod strip;
mod z_order;

#[test]
fn shortcut_fast_layout_click_does_not_leave_navigation_blocked_by_a_drag() {
    let mut app = layout();
    let mut cache = Cache::default();
    let point = pointer(&app, 1, 8., 8.);
    send(
        &mut app,
        &mut cache,
        point,
        &[
            press(Button::Left),
            iced::Event::Mouse(mouse::Event::ButtonReleased(Button::Left)),
        ],
    );
    assert_eq!(app.selected, Some(22));
    assert!(app.drag.is_none());
    app.query = "Fixture".into();
    send(
        &mut app,
        &mut cache,
        point,
        &[key_event(iced::keyboard::key::Named::Escape)],
    );
    assert!(app.query.is_empty());
}

#[test]
fn shortcut_ctrl_click_uses_the_modifier_at_the_layout_press() {
    let mut app = layout();
    let mut cache = Cache::default();
    // Keep the second card clear of the selected window drawn above it.
    app.windows[1].rect.left = 400;
    let point = pointer(&app, 1, 8., 8.);
    app.select_window(11, false);
    send(
        &mut app,
        &mut cache,
        point,
        &[
            iced::Event::Keyboard(iced::keyboard::Event::ModifiersChanged(
                iced::keyboard::Modifiers::CTRL,
            )),
            press(Button::Left),
            iced::Event::Mouse(mouse::Event::ButtonReleased(Button::Left)),
            iced::Event::Keyboard(iced::keyboard::Event::ModifiersChanged(
                iced::keyboard::Modifiers::empty(),
            )),
        ],
    );
    assert_eq!(app.selected_handles(), [11, 22]);
    assert!(!app.control_pressed);
    assert!(app.drag.is_none());
}

#[test]
fn shortcut_shift_click_uses_the_modifier_at_the_layout_press() {
    let mut app = layout();
    let mut cache = Cache::default();
    app.windows[1].rect.left = 400;
    let point = pointer(&app, 1, 8., 8.);
    app.select_window(11, false);
    send(
        &mut app,
        &mut cache,
        point,
        &[
            iced::Event::Keyboard(iced::keyboard::Event::ModifiersChanged(
                iced::keyboard::Modifiers::SHIFT,
            )),
            press(Button::Left),
            iced::Event::Mouse(mouse::Event::ButtonReleased(Button::Left)),
            iced::Event::Keyboard(iced::keyboard::Event::ModifiersChanged(
                iced::keyboard::Modifiers::empty(),
            )),
        ],
    );
    assert_eq!(app.selected_handles(), [11, 22]);
    assert!(!app.shift_pressed);
    assert!(app.drag.is_none());
}

#[test]
fn right_click_opens_front_card_and_blank_closes_it() {
    let mut app = layout();
    let mut cache = Cache::default();
    app.query = "missing".into();
    let point = pointer(&app, 1, 8.0, 8.0);
    let target = app.windows[1].target();
    send(&mut app, &mut cache, point, &[press(Button::Right)]);
    assert!(app.menu.state.is_open_on(&target));
    assert_eq!(app.selected, Some(target.hwnd));
    assert_eq!(app.menu.state.position(), Some(point));
    assert!(app.drag.is_none());

    let other = pointer(&app, 0, 8.0, 8.0);
    send(&mut app, &mut cache, other, &[press(Button::Right)]);
    assert!(app.menu.state.is_open_on(&app.windows[0].target()));
    send(
        &mut app,
        &mut cache,
        Point::new(4.0, 4.0),
        &[press(Button::Right)],
    );
    assert!(!app.menu.state.is_open());
    assert!(app.drag.is_none());
}

#[test]
fn another_screen_cannot_promote_a_selection_or_retire_an_unaffected_menu() {
    let mut app = layout();
    app.screens[1].rect = Rect {
        left: 960,
        top: 0,
        right: 1920,
        bottom: 640,
    };
    let mut other = app.windows[0].clone();
    other.screen = 1;
    other.hwnd = 33;
    other.title = "Another screen".into();
    other.rect.left += 960;
    other.rect.right += 960;
    app.windows.push(other);
    let [a, b, c] = std::array::from_fn(|i| app.windows[i].target());
    app.set_z_order(vec![b, a, c]);
    let point = pointer(&app, 1, 5., 5.);
    let hit = |app: &App| {
        app.layout_canvas()
            .hit(point.x, point.y, iced::Rectangle::with_size(SIZE))
    };
    app.select_window(a.hwnd, false);
    assert_eq!(hit(&app), Some(b.hwnd));
    app.select_window(c.hwnd, false);
    let _ = app.update(Message::Query("Fixture 11".into()));
    assert_eq!(hit(&app), Some(b.hwnd));
    let mut cache = Cache::default();
    send(&mut app, &mut cache, point, &[press(Button::Right)]);
    assert!(app.menu.state.is_open_on(&b));
    app.set_z_order(vec![c, b, a]);
    assert!(app.menu.state.is_open_on(&b));
    app.set_z_order(vec![c, a, b]);
    assert_eq!(hit(&app), Some(a.hwnd));
    assert!(!app.menu.state.is_open());
}

#[test]
fn layout_scroll_invalidates_queued_menu_action_before_reopen() {
    let mut app = layout();
    app.direction = LayoutDirection::Portrait;
    let mut cache = Cache::default();
    let point = pointer(&app, 1, 30.0, 15.0);
    send(&mut app, &mut cache, point, &[press(Button::Right)]);
    assert!(app.menu.state.is_open());
    let stale = activate(&app, Command::Action(WindowAction::Maximize));
    send(&mut app, &mut cache, Point::new(4.0, 4.0), &[wheel(-60.0)]);
    assert!(app.layout_scroll > 0);
    assert!(!app.menu.state.is_open());
    let point = pointer(&app, 1, 30.0, 15.0);
    send(&mut app, &mut cache, point, &[press(Button::Right)]);
    assert!(app.menu.state.is_open());
    let _ = app.update(stale);
    assert!(app.menu.state.is_open_on(&app.windows[1].target()));
    assert!(app.status.is_empty());
}

#[test]
fn layout_template_pointer_opens_and_chooses_the_batch_submenu() {
    use crate::templates::LayoutTemplate;
    let mut app = layout();
    app.select_window(11, false);
    app.select_window(22, true);
    let mut cache = Cache::default();
    let point = pointer(&app, 0, 8., 8.);
    send(&mut app, &mut cache, point, &[press(Button::Right)]);
    let parent = Point::new(point.x + 40., point.y + 60.);
    let hover = iced::Event::Mouse(mouse::Event::CursorMoved { position: parent });
    send(&mut app, &mut cache, parent, &[hover]);
    assert_eq!(
        app.menu.state.menu().highlighted(),
        Some(MenuItem::Templates)
    );
    let first = Point::new(parent.x + 240., parent.y);
    let messages = send_messages(
        &mut app,
        &mut cache,
        first,
        &[
            iced::Event::Mouse(mouse::Event::CursorMoved { position: first }),
            press(Button::Left),
            iced::Event::Mouse(mouse::Event::ButtonReleased(Button::Left)),
        ],
    );
    assert!(!app.menu.state.is_open(), "{messages:?}");
    assert_eq!(
        app.batch_preview().unwrap().kind,
        multi_select::BatchKind::Template(LayoutTemplate::LeftHalf)
    );
    assert_eq!(app.selected_handles(), [11, 22]);
    assert!(app.drag.is_none());
}

#[test]
fn layout_template_keyboard_keeps_the_group_and_replaces_an_arrangement() {
    use crate::templates::LayoutTemplate;
    use iced::keyboard::key::Named;

    let mut app = layout();
    app.select_window(11, false);
    app.select_window(22, true);
    let _ = app.update(Message::ArrangeSelectedPreview(LayoutTemplate::Stack));
    assert!(app.arrange_preview.is_some());
    let before = app.windows.clone();
    let mut cache = Cache::default();
    let point = pointer(&app, 0, 8., 8.);
    send(&mut app, &mut cache, point, &[press(Button::Right)]);
    assert!(app.menu.state.is_open_on(&app.windows[0].target()));
    assert_eq!(app.selected_handles(), [11, 22]);
    assert_eq!(app.selected, Some(22));
    for key in [Named::End, Named::ArrowUp, Named::ArrowUp, Named::ArrowUp] {
        send(&mut app, &mut cache, point, &[key_event(key)]);
    }
    let menu = app.menu.state.menu();
    assert_eq!(
        menu.item(menu.highlighted().unwrap()).unwrap().label,
        app.tr("layout_templates")
    );
    for key in [Named::ArrowRight, Named::Home, Named::Enter] {
        send(&mut app, &mut cache, point, &[key_event(key)]);
    }
    assert!(!app.menu.state.is_open());
    assert!(app.arrange_preview.is_none());
    let preview = app.batch_preview().unwrap();
    assert!(matches!(
        preview.kind,
        multi_select::BatchKind::Template(LayoutTemplate::LeftHalf)
    ));
    assert_eq!(preview.windows.len(), 2);
    assert_eq!(app.windows, before);
    assert!(app.last_move.is_none());
}

#[test]
fn layout_template_retargeting_a_group_rejects_both_old_commands() {
    use crate::templates::LayoutTemplate;
    let mut app = layout();
    app.windows.push(WindowInfo {
        hwnd: 33,
        ..app.windows[1].clone()
    });
    app.z_order.push(app.windows[2].target());
    app.select_window(22, false);
    app.select_window(33, true);
    let mut cache = Cache::default();
    let inside = pointer(&app, 1, 8., 8.);
    send(&mut app, &mut cache, inside, &[press(Button::Right)]);
    assert!(app.menu.state.is_open_on(&app.windows[1].target()));
    assert_eq!(app.selected_handles(), [22, 33]);
    let generation = app.menu.generation;
    let outside = pointer(&app, 0, 8., 8.);
    send(&mut app, &mut cache, outside, &[press(Button::Right)]);
    assert_eq!(app.selected_handles(), [11]);
    assert_eq!(
        app.menu
            .state
            .menu()
            .item(MenuItem::ArrangeMenu)
            .unwrap()
            .label,
        app.tr("arrange_current_screen")
    );
    for old in [
        MenuItem::Template(LayoutTemplate::Center),
        MenuItem::Arrange(LayoutTemplate::Stack),
    ] {
        let _ = app.update(Message::Menu(
            generation,
            context_menu::Event::Menu(dropdown_menu::Event::Activate(old)),
        ));
        assert!(app.menu.state.is_open_on(&app.windows[0].target()));
        assert!(app.arrange_preview.is_none() && app.batch_preview().is_none());
        assert!(app.status.is_empty());
    }
}

#[test]
fn layout_template_rejects_a_recycled_peer_even_when_the_hit_still_matches() {
    use crate::templates::LayoutTemplate;
    for choice in [
        MenuItem::Template(LayoutTemplate::RightHalf),
        MenuItem::Arrange(LayoutTemplate::Cascade),
    ] {
        let mut app = layout();
        app.select_window(11, false);
        app.select_window(22, true);
        open_templates(&mut app);
        app.windows[0].pid += 1;
        let _ = app.update(Message::Menu(
            app.menu.generation,
            context_menu::Event::Menu(dropdown_menu::Event::Activate(choice)),
        ));
        assert!(!app.menu.state.is_open());
        assert!(app.arrange_preview.is_none() && app.batch_preview().is_none());
        assert_eq!(app.status, app.tr("target_stale"));
    }
}

#[test]
fn arrange_layout_context_menu_previews_the_clicked_screen() {
    use crate::templates::LayoutTemplate;
    let mut app = layout();
    let mut cache = Cache::default();
    let point = pointer(&app, 1, 30.0, 15.0);
    send(&mut app, &mut cache, point, &[press(Button::Right)]);
    let _ = app.update(Message::Menu(
        app.menu.generation,
        context_menu::Event::Menu(dropdown_menu::Event::Activate(MenuItem::Arrange(
            LayoutTemplate::TileVertical,
        ))),
    ));
    let preview = app.arrange_preview.as_ref().unwrap();
    assert_eq!(preview.template, LayoutTemplate::TileVertical);
    assert_eq!(preview.participants[0].hwnd, 22);
    assert!(app.last_move.is_none());
}

#[test]
fn a_layout_menu_near_the_bottom_right_can_be_used_with_keys() {
    use iced::keyboard::key::Named;

    let mut app = layout();
    let mut cache = Cache::default();
    app.direction = LayoutDirection::Portrait;
    app.windows[1].rect.right = 960;
    app.windows[1].rect.bottom = 640;
    let bounds = crate::layout::layout_card_rect(&app.windows[1], &app.layout_geo().0);
    let point = Point::new(
        bounds.right.min(SIZE.width as i32) as f32 - 2.0,
        bounds.bottom.min(SIZE.height as i32) as f32 - 2.0,
    );
    let target = app.windows[1].target();
    send(&mut app, &mut cache, point, &[press(Button::Right)]);
    assert!(app.menu.state.is_open_on(&target));
    send(&mut app, &mut cache, point, &[key_event(Named::ArrowDown)]);
    assert_eq!(app.menu.state.menu().highlighted(), Some(MenuItem::Screens));
    send(&mut app, &mut cache, point, &[key_event(Named::ArrowRight)]);
    assert_eq!(app.menu.state.menu().depth(), 2);
    send(&mut app, &mut cache, point, &[key_event(Named::Escape)]);
    assert_eq!(app.menu.state.menu().depth(), 1);
    send(&mut app, &mut cache, point, &[key_event(Named::Escape)]);
    assert!(!app.menu.state.is_open());
    assert_eq!(app.selected, Some(target.hwnd));
}

#[test]
fn layout_menu_retires_after_target_bounds_change() {
    let mut app = layout();
    let mut cache = Cache::default();
    let point = pointer(&app, 1, 8.0, 8.0);
    send(&mut app, &mut cache, point, &[press(Button::Right)]);
    assert!(app.menu.state.is_open());
    let stale = activate(&app, Command::Action(WindowAction::Maximize));
    let hwnd = app.windows[1].hwnd;
    let mut rect = app.windows[1].rect;
    rect.right += 1;
    let _ = app.sync_window(
        hwnd,
        Some(WindowPlacement {
            rect,
            monitor: app.screens[0].monitor,
            state: WindowState::Normal,
            topmost: false,
        }),
    );
    assert!(!app.menu.state.is_open());
    let _ = app.update(stale);
    assert_eq!(app.selected, Some(hwnd));
    assert!(app.status.is_empty());
}

#[test]
#[ignore = "requires a private Windows desktop with disposable fixtures"]
fn desktop_layout_menu_click_and_stale_target() {
    let (mut app, [first, second]) = desktop_list();
    app.sync_z_order();
    app.view = App::new(&["layout".into()]).view;
    app.direction = LayoutDirection::Portrait;
    app.layout_viewport = SIZE;
    let mut cache = Cache::default();
    let first_before = win32::window_placement(first).unwrap();
    let second_before = win32::window_placement(second).unwrap();
    let point = pointer(&app, 1, 12.0, 12.0);
    let target = app.windows[1].target();

    send(&mut app, &mut cache, point, &[press(Button::Right)]);
    assert!(app.menu.state.is_open_on(&target));
    assert_eq!(win32::window_placement(second), Some(second_before));
    let center_item = Point::new(point.x + 40.0, point.y + 52.0);
    let release = iced::Event::Mouse(iced::mouse::Event::ButtonReleased(Button::Left));
    send(
        &mut app,
        &mut cache,
        center_item,
        &[press(Button::Left), release],
    );
    assert!(!app.menu.state.is_open());
    assert!(app.drag.is_none());
    assert_eq!(win32::window_placement(first), Some(first_before));
    assert_ne!(win32::window_placement(second), Some(second_before));

    let point = pointer(&app, 1, 12.0, 12.0);
    send(&mut app, &mut cache, point, &[press(Button::Right)]);
    assert!(app.menu.state.is_open_on(&target));
    let stale = activate(&app, Command::Action(WindowAction::Maximize));
    destroy_fixture(second);
    let _ = app.update(stale);
    assert!(app.status.contains("失效"));
    assert_eq!(win32::window_placement(first), Some(first_before));
    destroy_fixture(first);
}
