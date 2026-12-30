use super::*;
use crate::drag_trace::Trace;
use iced::advanced::renderer::Style;
use iced::futures::executor::ThreadPool;
use iced::mouse::{Button, Cursor, Event};
use iced_runtime::{task, user_interface::Cache, Action, UserInterface};
use std::sync::mpsc;
use std::time::Duration;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    DefWindowProcW, DispatchMessageW, GetMessageW, GetWindowLongPtrW, PostMessageW,
    PostQuitMessage, SetWindowLongPtrW, GWLP_USERDATA, GWLP_WNDPROC, MSG, WM_CLOSE, WM_DESTROY,
    WM_WINDOWPOSCHANGING,
};

unsafe extern "system" fn fixture(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if msg == WM_WINDOWPOSCHANGING {
        let delay = GetWindowLongPtrW(hwnd, GWLP_USERDATA);
        std::thread::sleep(Duration::from_millis(delay as u64));
    } else if msg == WM_DESTROY {
        PostQuitMessage(0);
    }
    DefWindowProcW(hwnd, msg, w, l)
}

// Poll once on the test UI thread, just as iced_winit::update does. Only
// pending streams reach iced's executor. A synchronous Win32 call would fail
// the first-poll assertion instead of silently passing a background benchmark.
fn schedule(work: iced::Task<Message>, pool: &ThreadPool, tx: &mpsc::Sender<Message>) {
    use iced::futures::{task::noop_waker_ref, StreamExt};
    let Some(mut stream) = task::into_stream(work) else {
        return;
    };
    let mut context = std::task::Context::from_waker(noop_waker_ref());
    assert!(stream.poll_next_unpin(&mut context).is_pending());
    let tx = tx.clone();
    pool.spawn_ok(async move {
        while let Some(action) = stream.next().await {
            if let Action::Output(message) = action {
                tx.send(message).unwrap();
            }
        }
    });
}

fn exercise(hwnd: usize, delay: isize, paced: bool) {
    let screens = enumerate_screens().unwrap();
    let win = enumerate_windows(0, &screens)
        .into_iter()
        .find(|win| win.hwnd == hwnd)
        .unwrap();
    let size = Size::new(840., 600.);
    let mut app = App {
        view: ViewSelector::new(Language::En, ViewMode::Layout, ThemeMode::System),
        windows: vec![win],
        screens,
        layout_viewport: size,
        ..App::default()
    };
    let mut renderer = iced::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.));
    let mut cache = Cache::default();
    let theme = app.palette().iced_theme();
    let bounds = Rectangle::with_size(size);
    let pool = ThreadPool::builder().pool_size(1).create().unwrap();
    let (tx, rx) = mpsc::channel();
    let trace = Trace::record();
    for pass in 0..10 {
        let card = layout_card_rect(&app.windows[0], &app.layout_geo().0);
        let mut point = Point::new((card.left + 24) as f32, (card.top + 24) as f32);
        let mut state = LayoutCanvasState::default();
        let mut send = |app: &mut App, event, point| {
            let action = app
                .layout_canvas()
                .handle_event(
                    &mut state,
                    &iced::Event::Mouse(event),
                    bounds,
                    Cursor::Available(point),
                )
                .unwrap();
            app.dispatch(action.into_inner().0.unwrap())
        };
        assert_eq!(
            send(&mut app, Event::ButtonPressed(Button::Left), point).units(),
            0
        );
        app.drag_trace = trace.clone();
        win32::PRINTS.set(0);
        for frame in 0..10 {
            let deadline = std::time::Instant::now() + Duration::from_micros(16667);
            for offset in [2., 2., 0.] {
                point.x += if pass % 2 == 0 { offset } else { -offset };
                assert_eq!(
                    send(&mut app, Event::CursorMoved { position: point }, point).units(),
                    0
                );
            }
            let mut ui = UserInterface::build(
                iced::Element::new(app.layout_canvas()),
                size,
                cache,
                &mut renderer,
            );
            let mut messages = Vec::new();
            let _ = ui.update(
                &[iced::Event::Window(iced::window::Event::RedrawRequested(
                    iced::time::Instant::now(),
                ))],
                Cursor::Available(point),
                &mut renderer,
                &mut iced::advanced::clipboard::Null,
                &mut messages,
            );
            assert!(messages.len() <= 1);
            if let Some(message) = messages.pop() {
                schedule(app.dispatch(message), &pool, &tx);
            }
            // The unpaced control drains each frame. Paced replay continues
            // sampling while the previous move is still in the Win32 call.
            let timeout = if paced {
                deadline.saturating_duration_since(std::time::Instant::now())
            } else {
                Duration::from_secs(3)
            };
            if let Ok(result) = rx.recv_timeout(timeout) {
                assert_eq!(app.dispatch(result).units(), 0);
                ui = UserInterface::build(
                    iced::Element::new(app.layout_canvas()),
                    size,
                    ui.into_cache(),
                    &mut renderer,
                );
            } else {
                assert!(paced);
            }
            ui.draw(
                &mut renderer,
                &theme,
                &Style {
                    text_color: theme.palette().text,
                },
                Cursor::Available(point),
            );
            cache = ui.into_cache();
            assert_eq!(win32::PRINTS.get(), 0, "frame {frame}");
            if paced {
                std::thread::sleep(deadline.saturating_duration_since(std::time::Instant::now()));
            }
        }
        let mut work = send(&mut app, Event::ButtonReleased(Button::Left), point);
        while app.drag.is_some() {
            schedule(work, &pool, &tx);
            work = app.dispatch(rx.recv_timeout(Duration::from_secs(3)).unwrap());
            let mut ui = UserInterface::build(
                iced::Element::new(app.layout_canvas()),
                size,
                cache,
                &mut renderer,
            );
            ui.draw(
                &mut renderer,
                &theme,
                &Style {
                    text_color: theme.palette().text,
                },
                Cursor::Available(point),
            );
            cache = ui.into_cache();
        }
        // PRINTS is thread-local. Poll just the preview on this thread.
        assert_eq!(app.dispatch(task_output(work)).units(), 0);
        assert_eq!(win32::PRINTS.get(), 1);
        assert!(app.last_move.is_some());
        assert_eq!(
            app.windows[0].rect,
            win32::window_placement(hwnd).unwrap().rect
        );
    }
    eprintln!(
        "delay_ms={delay} paced={paced} screens={:?} {}",
        app.screens,
        trace.report()
    );
}

#[test]
#[ignore = "requires a private Windows desktop with disposable fixtures"]
fn desktop_drag_latency() {
    for delay in [0, 25] {
        let (tx, rx) = mpsc::channel();
        let owner = std::thread::spawn(move || unsafe {
            let (_, [hwnd]) = menu_tests::desktop_list();
            let handle = HWND(hwnd as _);
            SetWindowLongPtrW(handle, GWLP_USERDATA, delay);
            assert_ne!(
                SetWindowLongPtrW(handle, GWLP_WNDPROC, fixture as *const () as isize),
                0
            );
            tx.send(hwnd).unwrap();
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
                DispatchMessageW(&msg);
            }
        });
        let hwnd = rx.recv().unwrap();
        let result = std::panic::catch_unwind(|| {
            exercise(hwnd, delay, false);
            exercise(hwnd, delay, true);
        });
        unsafe { PostMessageW(Some(HWND(hwnd as _)), WM_CLOSE, WPARAM(0), LPARAM(0)).unwrap() };
        owner.join().unwrap();
        result.unwrap();
    }
}
