use super::*;
use crate::app::canvas::LayoutCanvasState;
use crate::layout::{layout_scrollbar, LayoutScrollbar};
use iced::event::Status;
use iced::widget::canvas;
use iced::window::RedrawRequest;
use iced::Rectangle;

struct CanvasAction {
    messages: Vec<Message>,
    redraw: RedrawRequest,
    captured: bool,
}

fn canvas_action(
    app: &App,
    state: &mut LayoutCanvasState,
    event: iced::Event,
    cursor: mouse::Cursor,
) -> Option<CanvasAction> {
    let program = app.layout_canvas();
    let bounds = Rectangle::new(Point::ORIGIN, app.layout_viewport);
    <crate::app::canvas::LayoutCanvas as canvas::Program<Message>>::update(
        &program, state, &event, bounds, cursor,
    )
    .map(|action| {
        let (message, redraw, status) = action.into_inner();
        CanvasAction {
            messages: message.into_iter().collect(),
            redraw,
            captured: status == Status::Captured,
        }
    })
}

fn canvas_messages(
    app: &App,
    state: &mut LayoutCanvasState,
    event: iced::Event,
    point: Point,
) -> Vec<Message> {
    canvas_action(app, state, event, mouse::Cursor::Available(point))
        .map(|action| action.messages)
        .unwrap_or_default()
}

fn apply(app: &mut App, messages: Vec<Message>) {
    for message in messages {
        let _ = app.update(message);
    }
}

fn overflowing() -> App {
    let mut app = layout();
    app.direction = LayoutDirection::Portrait;
    assert!(app.layout_max_scroll() > 0);
    app
}

fn scrollbar(app: &App) -> LayoutScrollbar {
    layout_scrollbar(
        app.layout_viewport.width,
        app.layout_viewport.height,
        app.layout_scroll,
        app.layout_max_scroll(),
    )
    .expect("layout should overflow")
}

fn move_to(point: Point) -> iced::Event {
    iced::Event::Mouse(mouse::Event::CursorMoved { position: point })
}

fn release() -> iced::Event {
    iced::Event::Mouse(mouse::Event::ButtonReleased(Button::Left))
}

fn drag_origin(bar: LayoutScrollbar) -> Point {
    Point::new(
        bar.track.x + bar.track.width / 2.0,
        bar.thumb.y + bar.thumb.height * 0.25,
    )
}

#[test]
fn scrollbar_batch_uses_last_absolute_pointer_offset() {
    let mut app = overflowing();
    let mut state = LayoutCanvasState::default();
    let bar = scrollbar(&app);
    let start = drag_origin(bar);
    let grab = bar.grab_at(start);
    let desired_y =
        bar.track.y + bar.thumb.height * grab + (bar.track.height - bar.thumb.height) * 0.5;
    let outside_bottom = Point::new(app.layout_viewport.width + 400.0, bar.track.height + 200.0);
    let outside_top = Point::new(-200.0, -100.0);
    let middle = Point::new(bar.track.x + 2.0, desired_y);
    let max = app.layout_max_scroll();

    let mut messages = Vec::new();
    let press = canvas_action(
        &app,
        &mut state,
        press(Button::Left),
        mouse::Cursor::Available(start),
    )
    .expect("pressing the thumb should be handled");
    assert!(press.captured);
    assert!(matches!(
        press.messages.as_slice(),
        [Message::LayoutScrollTo(0)]
    ));
    messages.extend(press.messages);

    let down = canvas_action(
        &app,
        &mut state,
        move_to(outside_bottom),
        mouse::Cursor::Available(outside_bottom),
    )
    .expect("moving outside the canvas should keep dragging");
    assert!(down.captured);
    assert!(matches!(
        down.messages.as_slice(),
        [Message::LayoutScrollTo(offset)] if *offset == max
    ));
    messages.extend(down.messages);

    let up = canvas_action(
        &app,
        &mut state,
        move_to(outside_top),
        mouse::Cursor::Available(outside_top),
    )
    .expect("moving above and left of the canvas should keep dragging");
    assert!(matches!(
        up.messages.as_slice(),
        [Message::LayoutScrollTo(0)]
    ));
    messages.extend(up.messages);

    let final_offset = bar.scroll_offset(middle.y, grab, 0);
    let last = canvas_action(
        &app,
        &mut state,
        move_to(middle),
        mouse::Cursor::Available(middle),
    )
    .expect("moving back inside should keep dragging");
    assert!(matches!(
        last.messages.as_slice(),
        [Message::LayoutScrollTo(offset)] if *offset == final_offset
    ));
    messages.extend(last.messages);

    let released = canvas_action(
        &app,
        &mut state,
        release(),
        mouse::Cursor::Available(middle),
    )
    .expect("release should clear the drag and request a redraw");
    assert!(released.messages.is_empty());
    assert_eq!(released.redraw, RedrawRequest::NextFrame);
    assert!(canvas_messages(&app, &mut state, move_to(middle), middle).is_empty());

    apply(&mut app, messages);
    assert!(final_offset > 0 && final_offset < max);
    assert_eq!(app.layout_scroll, final_offset);
}

#[test]
fn scrollbar_thumb_drag_keeps_the_grab_ratio() {
    let mut app = overflowing();
    let half = app.layout_max_scroll() / 2;
    apply(&mut app, vec![Message::LayoutScrollTo(half)]);
    let bar = scrollbar(&app);
    let grab = 0.75;
    let start = Point::new(
        bar.track.x + bar.track.width / 2.0,
        bar.thumb.y + bar.thumb.height * grab,
    );
    let mut state = LayoutCanvasState::default();
    let press = canvas_messages(&app, &mut state, press(Button::Left), start);
    assert!(matches!(
        press.as_slice(),
        [Message::LayoutScrollTo(offset)] if (*offset - half).abs() <= 1
    ));

    let target_y =
        bar.track.y + bar.thumb.height * grab + (bar.track.height - bar.thumb.height) * 0.25;
    let target = Point::new(bar.track.x + 2.0, target_y);
    let expected = bar.scroll_offset(target_y, grab, half);
    let messages = canvas_messages(&app, &mut state, move_to(target), target);
    assert!(matches!(
        messages.as_slice(),
        [Message::LayoutScrollTo(offset)] if *offset == expected
    ));
    apply(&mut app, messages);
    assert_eq!(app.layout_scroll, expected);
    assert!(expected.abs_diff(half) < (app.layout_max_scroll() / 2) as u32);
}

#[test]
fn scrollbar_empty_track_click_centers_the_thumb_and_can_drag() {
    let mut app = overflowing();
    let bar = scrollbar(&app);
    let click = Point::new(bar.track.x + bar.track.width / 2.0, bar.track.height - 4.0);
    assert!(!bar.thumb.contains(click));
    assert_eq!(bar.grab_at(click), 0.5);
    let mut state = LayoutCanvasState::default();
    let expected = bar.scroll_offset(click.y, 0.5, 0);
    let press = canvas_messages(&app, &mut state, press(Button::Left), click);
    assert!(matches!(
        press.as_slice(),
        [Message::LayoutScrollTo(offset)] if *offset == expected
    ));
    apply(&mut app, press);
    assert_eq!(app.layout_scroll, expected);
    let bar = scrollbar(&app);
    let centered = Point::new(bar.track.x + 2.0, bar.track.height / 2.0);
    let expected = bar.scroll_offset(centered.y, 0.5, app.layout_scroll);
    let drag = canvas_messages(&app, &mut state, move_to(centered), centered);
    assert!(matches!(
        drag.as_slice(),
        [Message::LayoutScrollTo(offset)] if *offset == expected
    ));
    apply(&mut app, drag);
    assert_eq!(app.layout_scroll, expected);
}

#[test]
fn scrollbar_hover_changes_request_a_redraw_without_a_message() {
    let app = overflowing();
    let bar = scrollbar(&app);
    let mut state = LayoutCanvasState::default();
    let card = pointer(&app, 0, 20.0, 20.0);
    assert!(canvas_action(
        &app,
        &mut state,
        move_to(card),
        mouse::Cursor::Available(card)
    )
    .is_none());

    let rail = Point::new(bar.track.x + bar.track.width / 2.0, bar.track.height / 2.0);
    let hovered = canvas_action(
        &app,
        &mut state,
        move_to(rail),
        mouse::Cursor::Available(rail),
    )
    .expect("entering the rail should request a redraw");
    assert!(hovered.messages.is_empty());
    assert_eq!(hovered.redraw, RedrawRequest::NextFrame);
    assert!(canvas_action(
        &app,
        &mut state,
        move_to(rail),
        mouse::Cursor::Available(rail)
    )
    .is_none());
    let left = canvas_action(
        &app,
        &mut state,
        move_to(card),
        mouse::Cursor::Available(card),
    )
    .expect("leaving the rail should request a redraw");
    assert_eq!(left.redraw, RedrawRequest::NextFrame);
}

#[test]
fn scrollbar_takes_priority_over_a_card_for_left_and_right_buttons() {
    let mut app = overflowing();
    app.windows[0].rect = Rect {
        left: 0,
        top: 0,
        right: 1100,
        bottom: 240,
    };
    let bar = scrollbar(&app);
    let rail = Point::new(bar.track.x + bar.track.width / 2.0, 40.0);
    let card_point = pointer(&app, 0, 20.0, 20.0);
    assert!(
        crate::layout::layout_card_rect(&app.windows[0], &app.layout_geo().0)
            .contains(rail.x.floor() as i32, rail.y.floor() as i32,)
    );
    let mut cache = Cache::default();
    let selected = app.selected;

    let messages = send_messages(&mut app, &mut cache, rail, &[press(Button::Left)]);
    assert!(matches!(messages.as_slice(), [Message::LayoutScrollTo(_)]));
    assert_eq!(app.selected, selected);
    assert!(app.drag.is_none());

    let messages = send_messages(&mut app, &mut cache, rail, &[release()]);
    assert!(messages.is_empty());
    send(&mut app, &mut cache, card_point, &[press(Button::Right)]);
    assert!(app.menu.state.is_open_on(&app.windows[0].target()));

    send(&mut app, &mut cache, rail, &[press(Button::Right)]);
    assert!(!app.menu.state.is_open());
    assert_eq!(app.selected, Some(app.windows[0].hwnd));
}

#[test]
fn absolute_scroll_invalidates_click_and_queued_menu_commands() {
    let mut app = layout();
    let mut cache = Cache::default();
    let card = pointer(&app, 1, 20.0, 20.0);
    send(
        &mut app,
        &mut cache,
        card,
        &[press(Button::Left), release()],
    );
    assert!(app.last_click.is_some());

    let _ = app.update(Message::LayoutScrollTo(80));
    assert!(app.last_click.is_none());

    app.direction = LayoutDirection::Portrait;
    let target = app.windows[1].target();
    let point = pointer(&app, 1, 30.0, 15.0);
    send(&mut app, &mut cache, point, &[press(Button::Right)]);
    assert!(app.menu.state.is_open_on(&target));
    let stale = activate(&app, Command::Action(WindowAction::Maximize));
    let _ = app.update(Message::LayoutScrollTo(140));
    assert_eq!(app.layout_scroll, 140);
    assert!(!app.menu.state.is_open());
    let _ = app.update(Message::LayoutScrollTo(0));
    let point = pointer(&app, 1, 30.0, 15.0);
    send(&mut app, &mut cache, point, &[press(Button::Right)]);
    assert!(app.menu.state.is_open_on(&target));
    let _ = app.update(stale);
    assert!(app.menu.state.is_open_on(&target));
    assert!(app.status.is_empty());
}

#[test]
fn scrollbar_drag_clears_on_blur_resize_scale_direction_and_overflow_changes() {
    for change in ["blur", "resize", "scale", "direction", "overflow", "view"] {
        let mut app = overflowing();
        if change == "direction" {
            app.layout_viewport = Size::new(760.0, 300.0);
            app.direction = LayoutDirection::Portrait;
        }
        let mut state = LayoutCanvasState::default();
        let bar = scrollbar(&app);
        let start = drag_origin(bar);
        let started = canvas_messages(&app, &mut state, press(Button::Left), start);
        assert!(
            matches!(started.as_slice(), [Message::LayoutScrollTo(_)]),
            "{change}: press did not start a drag"
        );

        match change {
            "blur" => {
                let action = canvas_action(
                    &app,
                    &mut state,
                    iced::Event::Window(iced::window::Event::Unfocused),
                    mouse::Cursor::Available(start),
                )
                .expect("blur should clear the drag and request a redraw");
                assert!(action.messages.is_empty());
                assert_eq!(action.redraw, RedrawRequest::NextFrame);
            }
            "resize" => {
                app.layout_viewport = Size::new(700.0, 500.0);
            }
            "scale" => app.display_scale = 1.5,
            "direction" => {
                app.direction = LayoutDirection::Auto;
                assert!(app.layout_max_scroll() > 0);
            }
            "overflow" => {
                app.screens.truncate(1);
                assert_eq!(app.layout_max_scroll(), 0);
                let target = Point::new(795.0, 400.0);
                assert!(canvas_messages(&app, &mut state, move_to(target), target).is_empty());
                app.screens = overflowing().screens;
                assert!(app.layout_max_scroll() > 0);
            }
            "view" => {
                let mut cache = Cache::default();
                let size = SIZE;
                app.layout_viewport = Size::ZERO;
                let mut renderer = iced::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.0));
                let mut ui = UserInterface::build(
                    app.view(),
                    size,
                    std::mem::take(&mut cache),
                    &mut renderer,
                );
                let mut messages = Vec::new();
                let _ = ui.update(
                    &[iced::Event::Window(iced::window::Event::RedrawRequested(
                        iced::time::Instant::now(),
                    ))],
                    mouse::Cursor::Unavailable,
                    &mut renderer,
                    &mut clipboard::Null,
                    &mut messages,
                );
                cache = ui.into_cache();
                apply(&mut app, messages);
                assert!(app.layout_viewport.width > 0.0);
                let origin = Point::new(8.0, 46.0);
                let rail = Point::new(origin.x + app.layout_viewport.width - 5.0, origin.y + 60.0);
                let mut ui = UserInterface::build(
                    app.view(),
                    size,
                    std::mem::take(&mut cache),
                    &mut renderer,
                );
                let mut messages = Vec::new();
                let _ = ui.update(
                    &[press(Button::Left)],
                    mouse::Cursor::Available(rail),
                    &mut renderer,
                    &mut clipboard::Null,
                    &mut messages,
                );
                cache = ui.into_cache();
                assert!(
                    messages
                        .iter()
                        .any(|message| matches!(message, Message::LayoutScrollTo(_))),
                    "the full layout view did not hit its scrollbar at {rail:?}"
                );

                let _ = app.update(Message::ViewChanged(toggle_group::Event::Toggle(
                    ViewMode::List,
                )));
                let mut ui = UserInterface::build(
                    app.view(),
                    size,
                    std::mem::take(&mut cache),
                    &mut renderer,
                );
                let mut messages = Vec::new();
                let _ = ui.update(
                    &[iced::Event::Window(iced::window::Event::RedrawRequested(
                        iced::time::Instant::now(),
                    ))],
                    mouse::Cursor::Unavailable,
                    &mut renderer,
                    &mut clipboard::Null,
                    &mut messages,
                );
                cache = ui.into_cache();
                let _ = app.update(Message::ViewChanged(toggle_group::Event::Toggle(
                    ViewMode::Layout,
                )));
                let mut ui = UserInterface::build(
                    app.view(),
                    size,
                    std::mem::take(&mut cache),
                    &mut renderer,
                );
                let mut messages = Vec::new();
                let _ = ui.update(
                    &[move_to(rail)],
                    mouse::Cursor::Available(rail),
                    &mut renderer,
                    &mut clipboard::Null,
                    &mut messages,
                );
                assert!(messages.is_empty(), "{messages:?}");
                continue;
            }
            _ => {}
        }

        let target = Point::new(app.layout_viewport.width - 5.0, 100.0);
        let messages = canvas_messages(&app, &mut state, move_to(target), target);
        assert!(
            messages.is_empty(),
            "{change}: stale drag emitted {messages:?}"
        );
    }
}

#[test]
#[ignore = "requires a private Windows desktop with disposable fixtures"]
fn desktop_layout_scrollbar_pointer_flow_preserves_fixture_windows() {
    let _settings = IsolatedSettings::new();
    let (mut app, [first, second]) = desktop_list();
    app.view
        .group
        .update(toggle_group::Event::Toggle(ViewMode::Layout));
    app.direction = LayoutDirection::Portrait;
    app.layout_viewport = SIZE;
    if app.screens.len() < 2 {
        let screen = app.screens[0].clone();
        app.screens.push(Screen {
            monitor: screen.monitor.saturating_add(1),
            primary: false,
            ..screen
        });
    }
    let before = [
        win32::window_placement(first).unwrap(),
        win32::window_placement(second).unwrap(),
    ];
    let bar = scrollbar(&app);
    let start = drag_origin(bar);
    let outside = Point::new(
        app.layout_viewport.width + 300.0,
        app.layout_viewport.height + 200.0,
    );
    let mut cache = Cache::default();
    let press = send_messages(&mut app, &mut cache, start, &[press(Button::Left)]);
    assert!(matches!(press.as_slice(), [Message::LayoutScrollTo(_)]));
    let dragged = send_messages(&mut app, &mut cache, outside, &[move_to(outside)]);
    assert!(matches!(
        dragged.as_slice(),
        [Message::LayoutScrollTo(offset)] if *offset == app.layout_max_scroll()
    ));
    let released = send_messages(&mut app, &mut cache, outside, &[release()]);
    assert!(released.is_empty());
    let after_release = send_messages(&mut app, &mut cache, start, &[move_to(start)]);
    assert!(after_release.is_empty());
    let wheeled = send_messages(
        &mut app,
        &mut cache,
        Point::new(200.0, 200.0),
        &[wheel(60.0)],
    );
    assert!(wheeled
        .iter()
        .any(|message| matches!(message, Message::LayoutScroll(_))));
    assert!(app.layout_scroll < app.layout_max_scroll());
    assert_eq!(
        [
            win32::window_placement(first).unwrap(),
            win32::window_placement(second).unwrap(),
        ],
        before
    );
    destroy_fixture(first);
    destroy_fixture(second);
}
