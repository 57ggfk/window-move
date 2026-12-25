use super::canvas::LayoutCanvasState;
use super::*;
use crate::layout::layout_card_rect;
use crate::model::{Rect, WindowAction, WindowState};
use crate::win32::{self, apply_window_action, enumerate_screens, enumerate_windows, move_window};
use iced::{Point, Rectangle};

fn layout() -> App {
    App {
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
    let _ = app.update(Message::DragMove(138.0, 116.0, 540.0, 300.0));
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
fn overlap_follows_front_card_for_both_buttons_and_drag_start() {
    use iced::mouse::{Button, Cursor, Event};
    use iced::widget::canvas::Program;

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
    for (selected, query, scroll, expected) in [
        (None, "", 0, 1),
        (Some(0), "", 0, 0),
        (None, "small", 0, 0),
        (None, "", 80, 1),
        (Some(1), "small", 80, 1),
        (Some(0), "large", 80, 0),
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
                .update(&mut LayoutCanvasState::default(), &event, bounds, cursor)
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
            let _ = app.update(Message::DragMove(x + dx, y, width, height));
        }
        let _ = app.update(Message::DragEnd);
        let after = win32::window_placement(hwnd).unwrap();
        println!("jitter: {before:?} -> {after:?}");
        assert_eq!(after, before);
        assert_eq!(app.windows[0].rect, before.rect);
        let _ = app.update(Message::DragStart(hwnd, x, y, width, height));
        let _ = app.update(Message::DragMove(x + 4.0, y, width, height));
        let moved = win32::window_placement(hwnd).unwrap();
        println!("drag: {moved:?}");
        assert_ne!(moved.rect, before.rect);
        assert_eq!(moved.rect.top, before.rect.top);
        assert_eq!(moved.state, WindowState::Normal);
        assert_eq!(app.windows[0].rect, moved.rect);
        let moved_card = layout_card_rect(&app.windows[0], &app.layout_geo().0);
        assert!((moved_card.left - card.left - 4).abs() <= 1);
        assert!((moved_card.top - card.top).abs() <= 1);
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
                let _ = app.update(Message::DragMove(x - dx, y, width, height));
                assert_eq!(win32::window_placement(hwnd), Some(before));
                assert_eq!(app.windows[0].rect, before.rect);
            }
            let mut last = before;
            let mut first_offset = None;
            for (dx, dy) in [(-4.0, 0.0), (-10.0, -6.0), (0.0, 0.0)] {
                let _ = app.update(Message::DragMove(x + dx, y + dy, width, height));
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
