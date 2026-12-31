use super::canvas::LayoutCanvasState;
use super::*;
use crate::layout::layout_card_rect;
use crate::model::{Rect, WindowAction, WindowState};
use crate::win32::{self, apply_window_action, enumerate_screens, enumerate_windows, move_window};
use iced::{Point, Rectangle};

mod latency;

impl App {
    // Poll tasks on the owner thread in tests whose disposable HWND has no message pump.
    pub(super) fn drag_move_live(&mut self, x: f32, y: f32, size: Size) -> iced::Task<Message> {
        use iced::futures::executor::block_on_stream;
        let _ = self.update(pointer(x, y, size.width, size.height));
        let Some(input) = self.drag_frame() else {
            return iced::Task::none();
        };
        let task = self.update(Message::DragFrame(input));
        let Some(stream) = iced_runtime::task::into_stream(task) else {
            return iced::Task::none();
        };
        let mut follow_up = vec![];
        for action in block_on_stream(stream) {
            if let iced_runtime::Action::Output(message) = action {
                follow_up.push(self.update(message));
            }
        }
        iced::Task::batch(follow_up)
    }
}

fn pointer(x: f32, y: f32, width: f32, height: f32) -> Message {
    Message::DragMove(
        Point::new(x, y),
        Size::new(width, height),
        std::time::Instant::now(),
    )
}

#[test]
fn shared_direction_toggles_both_views() {
    super::view_tests::with_temp_preferences(|| {
        let mut app = App::default();
        assert_eq!(app.direction, LayoutDirection::Auto);
        for direction in [LayoutDirection::Portrait, LayoutDirection::Auto] {
            let _ = app.update(Message::Direction(direction));
            assert_eq!(app.direction, direction);
            assert_eq!(crate::settings::load().direction, direction);
        }
    });
}

fn list_app() -> App {
    let screens = vec![
        Screen {
            monitor: 1,
            rect: Rect {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1080,
            },
            primary: true,
            work_rect: None,
            dpi: 96,
        },
        Screen {
            monitor: 2,
            rect: Rect {
                left: 1920,
                top: 0,
                right: 3840,
                bottom: 1080,
            },
            primary: false,
            work_rect: None,
            dpi: 96,
        },
    ];
    let window = WindowInfo {
        hwnd: 7,
        pid: 1,
        title: "Fixture".into(),
        program: "app.exe".into(),
        screen: 0,
        rect: Rect {
            left: 100,
            top: 100,
            right: 500,
            bottom: 300,
        },
        state: WindowState::Normal,
        topmost: false,
    };
    App {
        screens,
        windows: vec![window],
        ..App::default()
    }
}

#[test]
fn early_close_defers_until_ready_but_exit_never_requires_a_tray() {
    use crate::win32::tray::TrayEvent;
    let mut app = App::default();
    assert_eq!(app.update(Message::CloseRequested).units(), 0);
    let assert_exit = |task| {
        let stream = iced_runtime::task::into_stream(task).unwrap();
        let mut actions = iced::futures::executor::block_on_stream(stream);
        assert!(matches!(actions.next(), Some(iced_runtime::Action::Exit)));
        assert!(actions.next().is_none());
    };
    assert_exit(app.update(Message::ManagerReady(0)));
    assert_eq!(app.update(Message::CloseRequested).units(), 0);
    assert!(!app.hidden());
    let mut app = App::default();
    app.suspend_manager();
    assert_exit(app.update(Message::Tray(TrayEvent::Exit)));
}

#[test]
fn hiding_manager_stops_observation_and_discards_pending_and_late_captures() {
    use iced::futures::executor::block_on_stream;

    let mut app = list_app();
    app.manager_hwnd = 123;
    app.shift_pressed = true;
    let pending = app.capture_previews();
    let generation = app.previews.generation;
    let subscriptions = app.subscription().units();
    assert_eq!(pending.units(), 1);
    app.suspend_manager();
    assert!(!app.shift_pressed);
    assert_eq!(app.subscription().units(), subscriptions - 1);
    assert!(app.previews.requests.is_empty());
    let pending = iced_runtime::task::into_stream(pending).unwrap();
    assert_eq!(block_on_stream(pending).count(), 0);
    let handle = iced::widget::image::Handle::from_rgba(1, 1, vec![0; 4]);
    let late = Preview {
        source: preview::Source::Normal,
        list: handle.clone(),
        layout: handle,
        captured: true,
        icon: None,
    };
    let _ = app.update(Message::PreviewReady(7, generation, late.clone(), None));
    let _ = app.update(Message::DesktopWindowListChanged);
    let _ = app.update(Message::DesktopScreensChanged(Vec::new()));
    assert_eq!(app.windows.len(), 1);
    assert_eq!(app.screens.len(), 2);
    assert!(app.previews.frames.is_empty());
    assert_eq!(app.request_previews(Some(7)).units(), 0);
    assert_eq!(app.previews.generation, generation);
    app.manager_state = lifecycle::ManagerState::Visible;
    assert_eq!(app.subscription().units(), subscriptions);
    assert_eq!(app.capture_previews().units(), 1);
    let _ = app.update(Message::PreviewReady(7, generation, late, None));
    assert!(app.previews.frames.is_empty());
}

#[test]
fn native_close_request_hides_or_exits_using_the_close_policy() {
    let assert_exit = |task| {
        let stream = iced_runtime::task::into_stream(task).unwrap();
        let mut actions = iced::futures::executor::block_on_stream(stream);
        assert!(matches!(actions.next(), Some(iced_runtime::Action::Exit)));
        assert!(actions.next().is_none());
    };
    let mut app = App::default();
    app.manager_state = lifecycle::ManagerState::Visible;
    app.close_action = crate::settings::CloseAction::Exit;
    app.manager_hwnd = 123;
    assert_exit(app.update(Message::ManagerCloseRequested));

    let mut app = App::default();
    app.manager_state = lifecycle::ManagerState::Visible;
    app.close_action = crate::settings::CloseAction::Tray;
    app.manager_hwnd = 0;
    assert_exit(app.update(Message::ManagerCloseRequested));
}

#[test]
fn list_drag_threshold_scroll_and_cancel_never_move_or_open_menus() {
    let mut app = list_app();
    let _ = app.update(Message::ListDragStart(7, 100.0, 40.0));
    let drag = app.drag.as_ref().unwrap();
    assert!(drag.list);
    assert!(!drag.moved);
    let _ = app.update(Message::ListDragMove(102.0, 41.0));
    assert!(!app.drag.as_ref().unwrap().moved);
    let _ = app.update(Message::ListDragEnd);
    assert!(app.drag.is_none());
    assert!(!app.menu.state.is_open());
    assert!(app.status.is_empty());

    app.list_scroll_y = 120.0;
    let _ = app.update(Message::ListDragStart(7, 100.0, 40.0));
    let _ = app.update(Message::ListDragMove(500.0, 40.0));
    assert!(app.drag.as_ref().unwrap().moved);
    let _ = app.update(Message::ListDragEnd);
    assert!(app.drag.is_none());
    assert!(app.status.is_empty());
    assert!(app.previews.requests.is_empty());

    let _ = app.update(Message::ListDragStart(7, 100.0, 40.0));
    let _ = app.update(Message::ListDragMove(500.0, 40.0));
    let _ = app.update(Message::Blur);
    assert!(app.drag.is_none());
    assert!(app.status.is_empty());
}

#[test]
fn list_drag_cannot_start_while_layout_view_is_active() {
    let mut app = list_app();
    app.view = App::new(&["layout".into()]).view;
    let _ = app.update(Message::ListDragStart(7, 100.0, 40.0));
    assert!(app.drag.is_none());
}

#[test]
fn list_view_hits_visible_drop_zones_in_both_directions() {
    use iced::advanced::clipboard;
    use iced::{mouse, Event, Point};
    use iced_runtime::{user_interface::Cache, UserInterface};
    let mut renderer = iced::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.));
    let size = Size::new(1080., 760.);
    let mut app = list_app();
    app.list_scroll_y = 120.;
    app.list_bounds = Rectangle::with_size(size);
    assert!(app.window_groups().iter().all(|(index, _)| *index == 0));
    let _ = app.update(Message::ListDragStart(7, 100., 40.));
    let _ = app.update(Message::ListDragMove(7., 40.));
    let panel = app.list_drag_panel.clone().unwrap();
    for expected in [0, 1] {
        let card = panel
            .cards
            .iter()
            .find(|card| card.screen == expected)
            .unwrap();
        let point = card.rect.center();
        let _ = app.update(Message::ListDragMove(point.x, point.y));
        let mut view = UserInterface::build(
            app.route_input(app.list_view()),
            size,
            Cache::default(),
            &mut renderer,
        );
        let mut messages = Vec::new();
        let _ = view.update(
            &[
                Event::Mouse(mouse::Event::CursorMoved { position: point }),
                Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
            ],
            mouse::Cursor::Available(point),
            &mut renderer,
            &mut clipboard::Null,
            &mut messages,
        );
        let hit = messages.iter().find_map(|m| match m {
            Message::ListDropTarget(target) => target.index_in(&app.screens),
            _ => None,
        });
        assert_eq!(
            hit,
            Some(expected),
            "card {expected} at {point:?}: {messages:?}"
        );
    }
    let _ = app.update(Message::ListDragStart(7, 100., 40.));
    let _ = app.update(Message::ListDragMove(7., 40.));
    let mut view = UserInterface::build(
        app.route_input(app.list_view()),
        size,
        Cache::default(),
        &mut renderer,
    );
    let mut messages = Vec::new();
    let _ = view.update(
        &[Event::Mouse(mouse::Event::ButtonReleased(
            mouse::Button::Left,
        ))],
        mouse::Cursor::Available(Point::new(1060., 740.)),
        &mut renderer,
        &mut clipboard::Null,
        &mut messages,
    );
    assert_eq!(
        messages
            .iter()
            .filter(|m| matches!(m, Message::ListDropTarget(_)))
            .count(),
        0
    );
}

pub(super) fn layout() -> App {
    App {
        language: Language::ZhCn,
        view: App::new(&["layout".into()]).view,
        layout_viewport: Size::new(540.0, 300.0),
        layout_scroll: 80,
        screens: vec![Screen {
            monitor: 1,
            rect: Rect {
                left: -1000,
                top: -400,
                right: 0,
                bottom: 600,
            },
            primary: true,
            work_rect: None,
            dpi: 96,
        }],
        windows: vec![WindowInfo {
            hwnd: 0,
            pid: 1,
            title: "small".into(),
            program: String::new(),
            screen: 0,
            rect: Rect {
                left: -800,
                top: -100,
                right: -600,
                bottom: 100,
            },
            state: WindowState::Normal,
            topmost: false,
        }],
        ..App::default()
    }
}

fn press(app: &mut App) {
    // At half scale with scroll applied the card starts at (120, 90).
    let _ = app.update(Message::DragStart(0, 135.0, 115.0, 540.0, 300.0));
    assert_eq!(app.drag.as_ref().unwrap().grab, (30, 50));
}

#[test]
fn click_and_jitter_never_request_a_move() {
    for (dx, dy) in [(0.0, 0.0), (3.0, 0.0), (1.0, -2.0)] {
        let mut app = layout();
        app.windows[0].state = WindowState::Maximized;
        let before = app.windows.clone();
        press(&mut app);
        let _ = app.drag_move(135.0 + dx, 115.0 + dy, app.layout_viewport, |_, _| {
            panic!("click requested a move")
        });
        assert_eq!(app.drag.as_ref().unwrap().target, None);
        let _ = app.update(Message::DragEnd);
        assert_eq!(app.selected, Some(0));
        assert_eq!(app.windows, before);
        assert!(app.previews.requests.is_empty());
    }
}

#[test]
fn layout_drag_thumbnail_follows_pending_motion_without_committing_it() {
    let mut app = layout();
    let before = app.windows[0].rect;
    press(&mut app);
    for dx in [2., 18., 24., 0.] {
        let _ = app.update(pointer(135. + dx, 115., 540., 300.));
        let canvas = app.layout_canvas();
        let drawn = canvas.draw_order()[0];
        let expected = if dx < 4. { 0 } else { (dx * 2.) as i32 };
        assert_eq!(drawn.rect.left, before.left + expected);
        assert_eq!(app.windows[0].rect, before);
        assert!(app.last_move.is_none() && app.previews.requests.is_empty());
    }
    let _ = app.update(pointer(160., 115., 540., 300.));
    let _ = app.update(pointer(-5., 115., 540., 300.));
    assert_eq!(
        app.layout_canvas().draw_order()[0].rect.left,
        before.left + 50
    );
    let _ = app.update(Message::Blur);
    assert_eq!(app.layout_canvas().draw_order()[0].rect, before);
}

#[test]
fn layout_drag_keeps_the_latest_legal_point_until_paint_or_release() {
    let mut app = layout();
    press(&mut app);
    for x in [139., 135., 147., 147., -30.] {
        assert_eq!(app.update(pointer(x, 115., 540., 300.)).units(), 0);
        assert!(app.drag.as_ref().is_some_and(|d| d.moved));
        assert!(app.previews.requests.is_empty());
    }
    let canvas = app.layout_canvas();
    let frame = canvas
        .handle_event(
            &mut LayoutCanvasState::default(),
            &iced::Event::Window(iced::window::Event::RedrawRequested(
                iced::time::Instant::now(),
            )),
            Rectangle::with_size(app.layout_viewport),
            iced::mouse::Cursor::Unavailable,
        )
        .unwrap()
        .into_inner()
        .0
        .unwrap();
    let _ = app.update(Message::Blur);
    assert!(app.drag.is_none());
    assert_eq!(app.update(frame).units(), 0);
    assert_eq!(app.windows[0].rect.left, -800);
    assert!(app.previews.requests.is_empty());
}

#[test]
fn one_iced_batch_preserves_the_threshold_even_with_a_shared_final_cursor() {
    use iced::mouse::{Button, Cursor, Event};
    let mut app = layout();
    let canvas = app.layout_canvas();
    let mut state = LayoutCanvasState::default();
    let bounds = Rectangle::with_size(app.layout_viewport);
    let start = Point::new(135., 115.);
    for event in [
        Event::ButtonPressed(Button::Left),
        Event::CursorMoved {
            position: Point::new(139., 115.),
        },
        Event::CursorMoved { position: start },
    ] {
        let action = canvas
            .handle_event(
                &mut state,
                &iced::Event::Mouse(event),
                bounds,
                Cursor::Available(start),
            )
            .unwrap();
        let _ = app.update(action.into_inner().0.unwrap());
    }
    assert!(app.drag.as_ref().unwrap().moved);
    assert!(app.drag_frame().is_some());
    assert!(app.previews.requests.is_empty());
    let target = app.windows[0].target();
    let _ = app.update(Message::DesktopChanged {
        placements: vec![(target, None)],
        reordered: false,
    });
    assert!(app.drag.is_none() && app.drag_frame().is_none());
    assert!(app.windows.is_empty());
}

#[test]
fn layout_drag_release_at_threshold_commits_even_without_a_move_event() {
    let mut app = layout();
    press(&mut app);
    let _ = app.update(Message::CardReleased(Point::new(139., 115.)));
    assert!(
        app.status.starts_with("移动失败"),
        "the invalid HWND must be checked on release"
    );
    assert!(app.drag.is_none() && app.last_click.is_none());
}

#[test]
fn drag_at_four_keeps_grab_through_scroll_and_return_to_origin() {
    let mut app = layout();
    press(&mut app);
    let mut requests = Vec::new();
    for (dx, dy) in [(2.0, -2.0), (0.0, 0.0)] {
        let current = app.windows[0].rect;
        let _ = app.drag_move(
            135.0 + dx,
            115.0 + dy,
            app.layout_viewport,
            |hwnd, position| {
                let (x, y) = position(current);
                requests.push((hwnd, x, y));
                Ok(WindowPlacement {
                    rect: Rect {
                        left: x,
                        top: y,
                        right: x + 200,
                        bottom: y + 200,
                    },
                    monitor: 1,
                    state: WindowState::Normal,
                    topmost: false,
                })
            },
        );
        assert!(app.previews.requests.is_empty());
    }
    assert_eq!(requests, [(0, -796, -104), (0, -800, -100)]);
    let _ = app.update(Message::DragEnd);
    assert_eq!(app.status, "已移动到 (-800, -100)");
    assert!(app.previews.requests.contains_key(&0));
}

#[test]
fn maximized_grab_tracks_the_restored_window_until_release() {
    for (grab, expected) in [
        ((500, 250), (100, 50)),
        ((960, 460), (192, 92)),
        ((960, 40), (192, 8)),
        ((40, 460), (8, 92)),
        ((999, 499), (199, 99)),
        ((30, 50), (30, 50)),
    ] {
        let mut app = layout();
        let window = &mut app.windows[0];
        window.state = WindowState::Maximized;
        window.rect = Rect {
            left: -1000,
            top: -200,
            right: 0,
            bottom: 300,
        };
        let x = 20.0 + grab.0 as f32 / 2.0;
        let y = 40.0 + grab.1 as f32 / 2.0;
        let _ = app.update(Message::DragStart(0, x, y, 540.0, 300.0));
        assert_eq!(app.drag.as_ref().unwrap().grab, grab);
        for (dx, dy) in [(-4, 0), (-11, -7), (0, 0)] {
            let _ = app.drag_move(
                x + dx as f32,
                y + dy as f32,
                app.layout_viewport,
                |_, position| {
                    let (left, top) = position(Rect {
                        left: 0,
                        top: 0,
                        right: 200,
                        bottom: 100,
                    });
                    Ok(WindowPlacement {
                        rect: Rect {
                            left,
                            top,
                            right: left + 200,
                            bottom: top + 100,
                        },
                        monitor: 1,
                        state: WindowState::Normal,
                        topmost: false,
                    })
                },
            );
            let rect = app.windows[0].rect;
            let pointer = (-1000 + grab.0 + 2 * dx, -200 + grab.1 + 2 * dy);
            assert_eq!((pointer.0 - rect.left, pointer.1 - rect.top), expected);
            assert!(rect.contains(pointer.0, pointer.1));
        }
        let moved = app.windows[0].rect;
        let _ = app.update(Message::DragEnd);
        assert_eq!(app.windows[0].rect, moved);
        assert_eq!(
            app.status,
            format!("已移动到 ({}, {})", moved.left, moved.top)
        );
    }
}

#[test]
fn queued_drag_across_mixed_dpi_keeps_last_real_point_through_monitor_gap() {
    let mut app = layout();
    app.screens.push(Screen {
        monitor: 2,
        primary: false,
        rect: Rect {
            left: 300,
            top: 0,
            right: 1900,
            bottom: 900,
        },
        work_rect: None,
        dpi: 144,
    });
    app.layout_viewport = Size::new(1080., 660.);
    app.layout_scroll = 0;
    let geo = app.layout_geo().0;
    let card = layout_card_rect(&app.windows[0], &geo);
    let start = Point::new((card.left + 8) as f32, (card.top + 12) as f32);
    app.drag_start(0, start.x, start.y, app.layout_viewport);
    let grab = app.drag.as_ref().unwrap().grab;
    let destination = geo.screen_rects[1];
    let x = (destination.left + 124) as f32;
    let y = (destination.top + 75) as f32;
    let real = geo.screen_point(1, x, y);
    let gap = (destination.left - 1) as f32;
    assert!(crate::layout::canvas_to_screen_with_origin(&geo, gap, y).is_none());
    for point in [start.x + 10., x, gap] {
        let _ = app.update(pointer(point, y, 1080., 660.));
    }
    let restored = app.windows[0].rect;
    let _ = app.drag_move(gap, y, app.layout_viewport, |_, position| {
        let (left, top) = position(restored);
        assert_eq!((left, top), (real.0 - grab.0, real.1 - grab.1));
        // The destination returned a DPI-adjusted position and size.
        Ok(WindowPlacement {
            rect: Rect {
                left: left + 2,
                top,
                right: left + 302,
                bottom: top + 300,
            },
            monitor: 2,
            state: WindowState::Normal,
            topmost: false,
        })
    });
    assert_eq!(app.windows[0].screen, 1);
    assert_eq!(app.windows[0].rect.width(), 300);
    assert_eq!(app.windows[0].rect.left, real.0 - grab.0 + 2);
    assert!(app.drag_frame().is_none() && app.previews.requests.is_empty());
    let _ = app.update(pointer(x, y, 1080., 660.));
    assert!(app.drag_frame().is_none());
}

#[test]
fn horizontal_drag_maps_from_the_upper_screen_even_when_listed_second() {
    let mut app = layout();
    app.screens.insert(
        0,
        Screen {
            monitor: 2,
            rect: Rect {
                left: 0,
                top: 0,
                right: 1000,
                bottom: 1000,
            },
            primary: false,
            work_rect: None,
            dpi: 96,
        },
    );
    app.windows[0].screen = 1;
    let _ = app.update(Message::DragStart(0, 135.0, 195.0, 1040.0, 740.0));
    let mut request = None;
    let current = app.windows[0].rect;
    let _ = app.drag_move(139.0, 195.0, app.layout_viewport, |_, position| {
        request = Some(position(current));
        Err(std::io::ErrorKind::PermissionDenied.into())
    });
    assert_eq!(request, Some((-792, -100)));
}

#[test]
fn stale_target_cancels_drag_and_release_preserves_failure() {
    let mut app = layout();
    let other = WindowInfo {
        hwnd: 1,
        ..app.windows[0].clone()
    };
    press(&mut app);
    app.drag.as_mut().unwrap().target = Some((-790, -100));
    let _ = app.drag_move_live(138.0, 116.0, app.layout_viewport);
    assert!(app.status.starts_with("移动失败"));
    assert!(app.windows.is_empty());
    let failure = app.status.clone();
    let _ = app.update(Message::DragEnd);
    app.windows.push(other);
    let _ = app.sync_window(1, None);
    assert_eq!(app.status, failure);
    assert_eq!(app.selected, None);
}

#[test]
fn press_on_overhanging_frame_keeps_the_drag_origin() {
    let mut app = layout();
    app.windows[0].rect.left = -1008;
    let _ = app.update(Message::DragStart(0, 18.0, 115.0, 540.0, 300.0));
    assert_eq!(app.drag.unwrap().grab, (4, 50));
}

#[test]
fn maximized_canvas_clips_hits_but_keeps_raw_drag_coordinates() {
    use iced::mouse::{Button, Cursor, Event};

    let mut app = layout();
    app.layout_scroll = 0;
    app.screens[0].rect = Rect {
        left: -1000,
        top: -400,
        right: 0,
        bottom: -100,
    };
    let raw = Rect {
        left: -1008,
        top: -408,
        right: 8,
        bottom: -92,
    };
    app.windows[0].state = WindowState::Maximized;
    app.windows[0].rect = raw;
    let (geometry, _) = app.layout_geo();
    assert_eq!(
        geometry.screen_rects[0],
        Rect {
            left: 20,
            top: 20,
            right: 520,
            bottom: 170
        }
    );
    assert_eq!(
        layout_card_rect(&app.windows[0], &geometry),
        geometry.screen_rects[0]
    );
    let canvas = app.layout_canvas();
    let bounds = Rectangle::new(Point::ORIGIN, app.layout_viewport);
    for (x, y) in [(19.5, 80.0), (520.0, 80.0), (270.0, 19.5), (270.0, 170.0)] {
        assert_eq!(canvas.hit(x, y, bounds), None, "outside ({x}, {y})");
    }
    for (x, y) in [(20.5, 80.0), (519.5, 80.0), (270.0, 20.5), (270.0, 169.5)] {
        assert_eq!(canvas.hit(x, y, bounds), Some(0), "inside ({x}, {y})");
    }
    let outside = canvas.handle_event(
        &mut LayoutCanvasState::default(),
        &iced::Event::Mouse(Event::ButtonPressed(Button::Left)),
        bounds,
        Cursor::Available(Point::new(19.5, 80.0)),
    );
    assert!(outside.is_none());

    let press = canvas
        .handle_event(
            &mut LayoutCanvasState::default(),
            &iced::Event::Mouse(Event::ButtonPressed(Button::Left)),
            bounds,
            Cursor::Available(Point::new(21.0, 80.0)),
        )
        .unwrap()
        .into_inner()
        .0
        .unwrap();
    assert!(matches!(press, Message::DragStart(0, x, y, ..) if x == 21.0 && y == 80.0));
    let _ = app.update(press);
    assert_eq!(app.drag.as_ref().unwrap().grab, (10, 128));
    assert_eq!(app.windows[0].rect, raw);

    let mut projected = None;
    let _ = app.drag_move(25.0, 80.0, app.layout_viewport, |_, position| {
        let (left, top) = position(raw);
        projected = Some((left, top));
        Ok(WindowPlacement {
            rect: Rect {
                left,
                top,
                right: left + raw.width(),
                bottom: top + raw.height(),
            },
            monitor: 1,
            state: WindowState::Normal,
            topmost: false,
        })
    });
    assert_eq!(projected, Some((-1000, -408)));
}

#[test]
fn maximized_empty_intersection_is_not_hit_with_the_mouse() {
    use iced::mouse::{Button, Cursor, Event};

    let mut app = layout();
    app.layout_scroll = 0;
    app.windows[0].state = WindowState::Maximized;
    app.windows[0].rect = Rect {
        left: 3000,
        top: 3000,
        right: 3400,
        bottom: 3300,
    };
    let (geometry, _) = app.layout_geo();
    let card = layout_card_rect(&app.windows[0], &geometry);
    assert!(card.width() <= 0 || card.height() <= 0);
    let canvas = app.layout_canvas();
    let bounds = Rectangle::new(Point::ORIGIN, app.layout_viewport);
    assert_eq!(canvas.hit(200.0, 100.0, bounds), None);
    assert!(canvas
        .handle_event(
            &mut LayoutCanvasState::default(),
            &iced::Event::Mouse(Event::ButtonPressed(Button::Left)),
            bounds,
            Cursor::Available(Point::new(200.0, 100.0)),
        )
        .is_none());
}

#[test]
fn overlap_follows_front_card_for_both_buttons_and_drag_start() {
    use iced::mouse::{Button, Cursor, Event};

    let mut app = layout();
    app.windows.push(WindowInfo {
        hwnd: 1,
        title: "large".into(),
        rect: Rect {
            left: -900,
            top: -200,
            right: -500,
            bottom: 200,
        },
        ..app.windows[0].clone()
    });
    app.z_order = vec![app.windows[1].target(), app.windows[0].target()];
    for (selected, query, scroll, expected) in [
        (None, "", 0, 1),
        (Some(0), "", 0, 1),
        (None, "small", 0, 1),
        (None, "", 80, 1),
        (Some(1), "small", 80, 1),
        (Some(0), "large", 80, 1),
        (None, "large", 80, 1),
    ] {
        app.selected = selected;
        let _ = app.update(Message::Query(query.into()));
        app.layout_scroll = scroll;
        let canvas = app.layout_canvas();
        assert_eq!(canvas.draw_order().last().unwrap().hwnd, expected);
        let bounds = Rectangle::new(Point::new(40.0, 60.0), app.layout_viewport);
        if scroll == 0 {
            assert_eq!(canvas.hit(135.0, 115.0, bounds), None);
        } else {
            assert_eq!(canvas.hit(135.0, 195.0, bounds), Some(1));
        }
        let cursor = Cursor::Available(Point::new(
            bounds.x + 135.0,
            bounds.y + 195.0 - scroll as f32,
        ));
        for button in [Button::Right, Button::Left] {
            let event = iced::Event::Mouse(Event::ButtonPressed(button));
            let action = canvas
                .handle_event(&mut LayoutCanvasState::default(), &event, bounds, cursor)
                .unwrap();
            let message = action.into_inner().0.unwrap();
            match message {
                Message::Menu(_, context_menu::Event::Open(target, point))
                    if button == Button::Right =>
                {
                    assert_eq!(target.hwnd, expected);
                    assert_eq!(point, Point::new(135.0, 195.0 - scroll as f32));
                }
                Message::DragStart(hwnd, ..) if button == Button::Left => {
                    assert_eq!(hwnd, expected)
                }
                _ => panic!("unexpected press: {message:?}"),
            }
            let _ = app.update(message);
            assert_eq!(app.selected, Some(expected));
            if button == Button::Left {
                assert_eq!(app.drag.take().unwrap().hwnd, expected);
            }
        }
    }
}

#[test]
#[ignore = "requires an interactive Windows desktop"]
fn desktop_drag_fixture() {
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
    let class: Vec<_> = "STATIC\0".encode_utf16().collect();
    let title: Vec<_> = "DragFixture\0".encode_utf16().collect();
    // WS_VISIBLE | WS_OVERLAPPEDWINDOW. This thread owns the only target.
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
    let mut app = App {
        language: Language::ZhCn,
        screens: enumerate_screens().unwrap(),
        view: App::new(&["layout".into()]).view,
        ..App::default()
    };
    let window = enumerate_windows(0, &app.screens)
        .into_iter()
        .find(|w| w.hwnd == hwnd)
        .unwrap();
    app.windows.push(window);
    let (width, height) = (840.0, 600.0);
    app.layout_viewport = Size::new(width, height);
    for state in [WindowState::Normal, WindowState::Maximized] {
        if state == WindowState::Maximized {
            apply_window_action(hwnd, WindowAction::Maximize).unwrap();
        }
        let before = win32::window_placement(hwnd).unwrap();
        assert_eq!(before.state, state);
        let _ = app.sync_window(hwnd, Some(before));
        let card = layout_card_rect(&app.windows[0], &app.layout_geo().0);
        let x = (card.left + 12) as f32;
        let y = (card.top + 10) as f32;
        let _ = app.update(Message::DragStart(hwnd, x, y, width, height));
        for dx in [1.0, 2.0, 3.0] {
            let _ = app.update(pointer(x + dx, y, width, height));
        }
        let _ = app.update(Message::DragEnd);
        let after = win32::window_placement(hwnd).unwrap();
        println!("jitter: {before:?} -> {after:?}");
        assert_eq!(after, before);
        assert_eq!(app.windows[0].rect, before.rect);
        let _ = app.update(Message::DragStart(hwnd, x, y, width, height));
        let _ = app.drag_move_live(x + 4.0, y, app.layout_viewport);
        let moved = win32::window_placement(hwnd).unwrap();
        println!("drag: {moved:?}");
        assert_ne!(moved.rect, before.rect);
        assert_eq!(moved.rect.top, before.rect.top);
        assert_eq!(moved.state, WindowState::Normal);
        assert_eq!(app.windows[0].rect, moved.rect);
        let moved_card = layout_card_rect(&app.windows[0], &app.layout_geo().0);
        let (geo, _) = app.layout_geo();
        let index = app.windows[0].screen;
        let screen = geo.screen_rects[index];
        let origin = geo.screen_real_rects[index];
        let scale = geo.scales[index];
        assert_eq!(
            moved_card,
            Rect {
                left: screen.left + ((moved.rect.left - origin.left) as f32 * scale) as i32,
                top: screen.top + ((moved.rect.top - origin.top) as f32 * scale) as i32,
                right: screen.left + ((moved.rect.right - origin.left) as f32 * scale) as i32,
                bottom: screen.top + ((moved.rect.bottom - origin.top) as f32 * scale) as i32,
            }
        );
        if state == WindowState::Normal {
            assert!((moved_card.left - card.left - 4).abs() <= 1);
            assert!((moved_card.top - card.top).abs() <= 1);
        }
        // Simulate an external position change followed by a denied second move.
        let actual = move_window(hwnd, 64, 64).unwrap();
        let _ = app.drag_move(x + 34.0, y + 34.0, app.layout_viewport, |_, _| {
            Err(std::io::ErrorKind::PermissionDenied.into())
        });
        let _ = app.update(Message::DragEnd);
        assert_eq!(app.windows[0].rect, actual.rect);
        assert!(app.status.starts_with("移动失败"));
    }
    for state in [WindowState::Normal, WindowState::Maximized] {
        for fraction in [0.95, 0.5] {
            let normal = move_window(hwnd, 64, 64).unwrap().rect;
            if state == WindowState::Maximized {
                apply_window_action(hwnd, WindowAction::Maximize).unwrap();
            }
            let before = win32::window_placement(hwnd).unwrap();
            assert_eq!(before.state, state);
            let _ = app.sync_window(hwnd, Some(before));
            let (geo, _) = app.layout_geo();
            let index = app.windows[0].screen;
            let screen = geo.screen_rects[index];
            let origin = geo.screen_real_rects[index];
            let scale = geo.scales[index];
            let x = screen.left as f32
                + scale
                    * ((before.rect.left - origin.left) as f32
                        + before.rect.width() as f32 * fraction);
            let y = screen.top as f32
                + scale
                    * ((before.rect.top - origin.top) as f32
                        + before.rect.height() as f32 * fraction);
            let _ = app.update(Message::DragStart(hwnd, x, y, width, height));
            for dx in [1.0, 2.0, 3.0] {
                let _ = app.update(pointer(x - dx, y, width, height));
                assert_eq!(win32::window_placement(hwnd), Some(before));
                assert_eq!(app.windows[0].rect, before.rect);
            }
            let mut last = before;
            let mut first_offset = None;
            for (dx, dy) in [(-4.0, 0.0), (-10.0, -6.0), (0.0, 0.0)] {
                let _ = app.drag_move_live(x + dx, y + dy, app.layout_viewport);
                let moved = win32::window_placement(hwnd).unwrap();
                let pointer = geo.screen_point(index, x + dx, y + dy);
                let offset = (pointer.0 - moved.rect.left, pointer.1 - moved.rect.top);
                println!("{state:?} grab={fraction} delta=({dx},{dy}) pointer={pointer:?} offset={offset:?} rect={:?}", moved.rect);
                assert_eq!(moved.state, WindowState::Normal);
                assert_eq!(moved.rect.width(), normal.width());
                assert_eq!(moved.rect.height(), normal.height());
                assert!(moved.rect.contains(pointer.0, pointer.1));
                assert_eq!(offset, *first_offset.get_or_insert(offset));
                assert!((offset.0 as f32 - normal.width() as f32 * fraction).abs() <= 1.0);
                assert!((offset.1 as f32 - normal.height() as f32 * fraction).abs() <= 1.0);
                assert_eq!(app.windows[0].rect, moved.rect);
                let card = layout_card_rect(&app.windows[0], &geo);
                assert!(card.contains((x + dx) as i32, (y + dy) as i32));
                last = moved;
            }
            let _ = app.update(Message::DragEnd);
            assert_eq!(win32::window_placement(hwnd), Some(last));
            assert_eq!(app.windows[0].rect, last.rect);
            assert_eq!(
                app.status,
                format!("已移动到 ({}, {})", last.rect.left, last.rect.top)
            );
        }
    }
    assert_ne!(unsafe { DestroyWindow(hwnd) }, 0);
}

fn task_output(task: iced::Task<Message>) -> Message {
    use iced::futures::executor::block_on_stream;
    let mut stream = block_on_stream(iced_runtime::task::into_stream(task).unwrap());
    let Some(iced_runtime::Action::Output(message)) = stream.next() else {
        panic!("expected one task reply")
    };
    assert!(stream.next().is_none());
    message
}

#[test]
#[ignore = "requires a private Windows desktop with disposable fixtures"]
fn desktop_drag_release_barrier_and_stale_callbacks() {
    use iced::mouse::{Button, Cursor, Event};
    let (mut app, [hwnd]) = menu_tests::desktop_list();
    app.view
        .group
        .update(toggle_group::Event::Toggle(ViewMode::Layout));
    let size = Size::new(840., 600.);
    app.layout_viewport = size;
    let original = win32::window_placement(hwnd).unwrap();
    let geo = app.layout_geo().0;
    let card = layout_card_rect(&app.windows[0], &geo);
    let point = |dx: f32| Point::new(card.left as f32 + 18. + dx, card.top as f32 + 18.);
    let start = point(0.);
    let begin = || Message::DragStart(hwnd, start.x, start.y, size.width, size.height);
    let moved = |dx| pointer(point(dx).x, start.y, size.width, size.height);
    let expected = |dx| {
        let screen = app.windows[0].screen;
        let x = |p: Point| geo.screen_point(screen, p.x, p.y).0;
        original.rect.left + x(point(dx)) - x(start)
    };
    let last = expected(36.);
    let middle = expected(16.);
    // Press, move and release can all be emitted from one unchanged canvas.
    let canvas = app.layout_canvas();
    let mut state = LayoutCanvasState::default();
    let events = [
        (Event::ButtonPressed(Button::Left), start),
        (
            Event::CursorMoved {
                position: point(16.),
            },
            point(16.),
        ),
        (Event::ButtonReleased(Button::Left), point(36.)),
    ];
    let batch = events.map(|(event, p)| {
        canvas
            .handle_event(
                &mut state,
                &iced::Event::Mouse(event),
                Rectangle::with_size(size),
                Cursor::Available(p),
            )
            .unwrap()
            .into_inner()
            .0
            .unwrap()
    });
    let [down, motion, up] = batch;
    win32::PRINTS.set(0);
    let _ = app.update(down);
    assert_eq!(app.update(motion).units(), 0);
    let task = app.update(up);
    assert_eq!(win32::window_placement(hwnd), Some(original));
    assert!(app.last_move.is_none() && app.previews.requests.is_empty());
    let done = task_output(task);
    assert_eq!(win32::window_placement(hwnd).unwrap().rect.left, last);
    let preview = app.update(done.clone());
    assert!(app.drag.is_none());
    assert_eq!(app.last_move.as_ref().unwrap().entries.len(), 1);
    assert_eq!(app.update(done).units(), 0);
    assert_eq!(win32::PRINTS.get(), 0);
    let _ = app.update(task_output(preview));
    assert_eq!(win32::PRINTS.get(), 1);
    let _ = app.update(Message::UndoMove);
    assert_eq!(win32::window_placement(hwnd), Some(original));

    // One operation in flight, a replaceable pending point, then release in a gap.
    let _ = app.update(begin());
    for dx in [4., 0., 16., 16.] {
        assert_eq!(app.update(moved(dx)).units(), 0);
    }
    let frame = Message::DragFrame(app.drag_frame().unwrap());
    let work = app.update(frame.clone());
    assert!(app.drag_frame().is_none());
    assert_eq!(app.layout_canvas().draw_order()[0].rect.left, middle);
    assert_eq!(app.windows[0].rect, original.rect);
    assert_eq!(app.update(frame.clone()).units(), 0);
    for dx in [30., 16., 26., 36., 36.] {
        assert_eq!(app.update(moved(dx)).units(), 0);
    }
    let _ = app.update(Message::CardReleased(Point::new(-12., start.y)));
    assert_eq!(app.layout_canvas().draw_order()[0].rect.left, last);
    let _ = app.update(moved(65.));
    assert_eq!(app.update(Message::DragEnd).units(), 0);
    let reply = task_output(work);
    assert_eq!(win32::window_placement(hwnd).unwrap().rect.left, middle);
    let end = app.update(reply.clone());
    assert_eq!(app.layout_canvas().draw_order()[0].rect.left, last);
    assert_eq!(app.windows[0].rect.left, middle);
    assert_eq!(app.update(reply.clone()).units(), 0);
    assert_eq!(app.update(Message::UndoMove).units(), 0);
    assert!(app.last_move.is_none());
    assert_eq!(app.capture_previews().units(), 0);
    assert_eq!(win32::PRINTS.get(), 1);
    let result = task_output(end);
    let preview = app.update(result.clone());
    assert_eq!(app.windows[0].rect.left, last);
    assert_eq!(
        app.last_move.as_ref().unwrap().entries[0].1.placement(),
        original
    );
    assert_eq!(app.update(result).units(), 0);
    let _ = app.update(task_output(preview));
    assert_eq!(win32::PRINTS.get(), 2);
    let _ = app.update(Message::UndoMove);
    assert_eq!(win32::window_placement(hwnd), Some(original));

    // A return to the last submitted point retracts a pending move, even at release.
    let _ = app.update(begin());
    let _ = app.update(moved(16.));
    assert_eq!(app.update(frame).units(), 0);
    let work = app.update(Message::DragFrame(app.drag_frame().unwrap()));
    let _ = app.update(moved(36.));
    let _ = app.update(Message::CardReleased(point(16.)));
    let preview = app.update(task_output(work));
    assert!(app.drag.is_none());
    assert_eq!(app.windows[0].rect.left, middle);
    let _ = app.update(task_output(preview));
    assert_eq!(win32::PRINTS.get(), 3);
    let _ = app.update(Message::UndoMove);
    assert_eq!(win32::window_placement(hwnd), Some(original));

    // Cancel before the worker runs and release a new gesture before it drains.
    let _ = app.update(begin());
    let _ = app.update(moved(36.));
    let old = app.update(Message::DragFrame(app.drag_frame().unwrap()));
    let _ = app.update(Message::Blur);
    assert!(app.drag.is_none());
    let _ = app.update(Message::Focus);
    let _ = app.update(begin());
    assert_eq!(app.update(Message::CardReleased(point(16.))).units(), 0);
    let next = app.update(task_output(old));
    assert_eq!(win32::window_placement(hwnd), Some(original));
    assert_eq!(app.update(reply).units(), 0);
    let preview = app.update(task_output(next));
    assert_eq!(app.windows[0].rect.left, middle);
    let _ = app.update(task_output(preview));
    assert_eq!(win32::PRINTS.get(), 4);
    let _ = app.update(Message::UndoMove);
    assert_eq!(win32::window_placement(hwnd), Some(original));

    // A result already produced before blur owns the undo. The newer, unsent
    // point must never follow it across focus loss.
    let _ = app.update(begin());
    let _ = app.update(moved(16.));
    let completed = task_output(app.update(Message::DragFrame(app.drag_frame().unwrap())));
    let _ = app.update(moved(36.));
    assert_eq!(app.update(Message::Blur).units(), 0);
    let preview = app.update(completed);
    assert!(app.drag.is_none());
    assert_eq!(app.windows[0].rect.left, middle);
    let _ = app.update(task_output(preview));
    assert_eq!(win32::PRINTS.get(), 5);
    let _ = app.update(Message::Focus);
    let _ = app.update(Message::UndoMove);
    assert_eq!(win32::window_placement(hwnd), Some(original));

    let _ = app.update(begin());
    let _ = app.update(moved(16.));
    let old = app.update(Message::DragFrame(app.drag_frame().unwrap()));
    let _ = app.update(moved(36.));
    let _ = app.update(Message::DesktopScreensChanged(Vec::new()));
    assert_eq!(app.update(task_output(old)).units(), 0);
    assert!(app.drag.is_none() && app.last_move.is_none());
    assert_eq!(win32::window_placement(hwnd), Some(original));

    let _ = app.update(begin());
    let work = app.update(Message::CardReleased(point(16.)));
    menu_tests::destroy_fixture(hwnd);
    let _ = app.update(task_output(work));
    assert!(app.status.starts_with("移动失败"));
    assert!(app.windows.is_empty() && app.drag.is_none() && app.last_move.is_none());
    assert_eq!(win32::PRINTS.get(), 5);
}

#[test]
fn update_check_request_guards_against_reentry_and_finishes_cleanly() {
    let mut app = App::default();
    let _ = app.update(Message::CheckUpdate);
    assert!(app.update_checking);
    assert!(!app.status.is_empty());
    let first = app.status.clone();
    let _ = app.update(Message::Tray(crate::win32::tray::TrayEvent::CheckUpdate));
    assert!(app.update_checking);
    assert_eq!(app.status, first);
    let _ = app.update(Message::UpdateChecked(
        crate::update_check::UpdateOutcome::NoRelease,
    ));
    assert!(!app.update_checking);
    assert_eq!(app.status, "No release has been published yet");
}

#[test]
fn update_results_render_in_the_selected_language() {
    let mut app = App::default();
    app.language = crate::i18n::Language::ZhCn;
    let _ = app.update(Message::UpdateChecked(
        crate::update_check::UpdateOutcome::Available {
            latest: "0.1.1".into(),
            current: "0.1.0".into(),
        },
    ));
    assert!(app.status.contains("v0.1.1"));
    assert!(app.status.contains("v0.1.0"));
    assert!(app.status.contains("GitHub Releases"));

    app.language = crate::i18n::Language::ZhTw;
    let _ = app.update(Message::UpdateChecked(
        crate::update_check::UpdateOutcome::UpToDate {
            version: "0.1.0".into(),
        },
    ));
    assert_eq!(app.status, "已是最新版本 v0.1.0");

    app.language = crate::i18n::Language::En;
    let _ = app.update(Message::UpdateChecked(
        crate::update_check::UpdateOutcome::Failed("offline".into()),
    ));
    assert!(app.status.contains("offline"));
    assert!(app.status.contains("no popup"));
}
