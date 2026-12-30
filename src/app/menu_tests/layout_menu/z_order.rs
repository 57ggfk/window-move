use super::*;
use crate::app::menu_tests::hidden::next_watch_event;
use crate::app::tracking::WatchDesktop;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindow, SetWindowPos, GW_HWNDLAST, GW_HWNDPREV, HWND_BOTTOM, HWND_TOPMOST, SWP_NOACTIVATE,
    SWP_NOMOVE, SWP_NOSIZE,
};

fn position(hwnd: usize, after: HWND) {
    unsafe {
        SetWindowPos(
            HWND(hwnd as _),
            Some(after),
            0,
            0,
            0,
            0,
            SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE,
        )
        .unwrap();
    }
}

// Independent check from the bottom, using only the three disposable HWNDs.
fn assert_stack(app: &App, handles: [usize; 3], expected: [usize; 3]) {
    let index = |hwnd| handles.iter().position(|&item| item == hwnd);
    let mut chain = Vec::new();
    let mut current = unsafe { GetWindow(HWND(handles[0] as _), GW_HWNDLAST) };
    for _ in 0..1024 {
        let Ok(hwnd) = current else { break };
        if let Some(i) = index(hwnd.0 as usize) {
            chain.push(i);
        }
        current = unsafe { GetWindow(hwnd, GW_HWNDPREV) };
    }
    chain.reverse();
    let callbacks: Vec<_> = enumerate_windows(0, &app.screens)
        .iter()
        .filter_map(|w| index(w.hwnd))
        .collect();
    let saved: Vec<_> = app.z_order.iter().filter_map(|t| index(t.hwnd)).collect();
    let canvas = app.layout_canvas();
    let drawn: Vec<_> = canvas
        .draw_order()
        .iter()
        .filter_map(|w| index(w.hwnd))
        .rev()
        .collect();
    println!("EnumWindows={callbacks:?} system={chain:?} layout={saved:?}");
    assert_eq!(chain, expected);
    assert_eq!(saved, chain);
    assert_eq!(drawn, chain);
}

#[test]
#[ignore = "requires a private Windows desktop with disposable fixtures"]
fn desktop_layout_z_order_watcher_and_release_follow_the_live_chain() {
    let (mut app, handles) = desktop_list::<3>();
    let [a, b, c] = handles;
    for hwnd in handles {
        position(hwnd, HWND_BOTTOM);
    }
    app.view
        .group
        .update(toggle_group::Event::Toggle(ViewMode::Layout));
    app.layout_viewport = SIZE;
    app.refresh();
    assert_stack(&app, handles, [0, 1, 2]);
    let original = app.windows.clone();
    let mut watch = WatchDesktop::new(&app).run();
    let first = next_watch_event(&mut watch);
    assert!(matches!(first, Message::DesktopBaseline(_)));
    let _ = app.update(first);

    let point = pointer(
        &app,
        app.windows.iter().position(|w| w.hwnd == a).unwrap(),
        10.,
        10.,
    );
    let mut cache = Cache::default();
    send(&mut app, &mut cache, point, &[press(Button::Right)]);
    assert!(app.menu.state.is_open_on(&WindowTarget {
        hwnd: a,
        pid: std::process::id()
    }));
    let stale = activate(&app, Command::Action(WindowAction::Maximize));
    let generation = app.previews.generation;
    win32::PRINTS.set(0);
    position(a, HWND_BOTTOM);
    let change = next_watch_event(&mut watch);
    assert!(
        matches!(&change, Message::DesktopChanged { placements, reordered:true } if placements.is_empty())
    );
    assert_eq!(app.update(change.clone()).units(), 0);
    assert_stack(&app, handles, [1, 2, 0]);
    assert!(!app.menu.state.is_open());
    send(&mut app, &mut cache, point, &[press(Button::Right)]);
    let _ = app.update(stale);
    assert!(app.menu.state.is_open_on(&WindowTarget {
        hwnd: b,
        pid: std::process::id()
    }));
    app.menu.cancel();

    let _ = app.update(Message::DragStart(
        b,
        point.x,
        point.y,
        SIZE.width,
        SIZE.height,
    ));
    let grab = app.drag.as_ref().unwrap().grab;
    position(b, HWND_BOTTOM);
    let during_drag = next_watch_event(&mut watch);
    assert_eq!(app.update(during_drag).units(), 0);
    assert_eq!(app.drag.as_ref().unwrap().grab, grab);
    assert!(app.z_order_deferred);
    assert_eq!(app.z_order[0].hwnd, b);
    // Another change before release must supersede the deferred observation.
    position(c, HWND_BOTTOM);
    assert_eq!(app.update(Message::CardReleased(point)).units(), 0);
    assert_stack(&app, handles, [0, 1, 2]);
    assert_eq!(app.windows, original);
    assert_eq!(app.previews.generation, generation);
    assert_eq!(win32::PRINTS.get(), 0);
    drop(watch);

    // Replay a late signal after the chain has moved on.
    let _ = app.update(change);
    assert_stack(&app, handles, [0, 1, 2]);
    for hwnd in handles {
        destroy_fixture(hwnd);
    }
}

#[test]
#[ignore = "requires a private Windows desktop with disposable fixtures"]
fn desktop_layout_z_order_catches_members_arriving_before_the_first_poll() {
    let (mut app, handles) = desktop_list::<3>();
    let [a, b, c] = handles;
    app.view
        .group
        .update(toggle_group::Event::Toggle(ViewMode::Layout));
    app.layout_viewport = SIZE;
    // The UI's enumeration happened before the third fixture was visible.
    app.windows.retain(|win| win.hwnd != c);
    app.sync_z_order();
    position(a, HWND_BOTTOM);
    position(b, HWND_BOTTOM);
    let mut watcher = WatchDesktop::new(&app).run();
    let _ = app.update(next_watch_event(&mut watcher));
    drop(watcher);
    assert_stack(&app, handles, [2, 0, 1]);
    for hwnd in handles {
        destroy_fixture(hwnd);
    }
}

#[test]
#[ignore = "requires a private Windows desktop with disposable fixtures"]
fn desktop_layout_z_order_refresh_and_topmost_group() {
    let (mut app, handles) = desktop_list::<3>();
    let [a, b, c] = handles;
    app.view
        .group
        .update(toggle_group::Event::Toggle(ViewMode::Layout));
    app.layout_viewport = SIZE;
    position(a, HWND_BOTTOM);
    position(b, HWND_BOTTOM);
    position(b, HWND_TOPMOST);
    assert!(win32::window_placement(b).unwrap().topmost);
    let _ = app.update(Message::Refresh);
    assert_stack(&app, handles, [1, 2, 0]);
    let target = app.windows.iter().find(|w| w.hwnd == a).unwrap().target();
    app.selected = Some(a);
    let _ = app.update(Message::Run(
        target,
        Command::Action(WindowAction::ToggleTopmost),
    ));
    assert!(app.selected_window().unwrap().topmost);
    assert_stack(&app, handles, [0, 1, 2]);
    assert!(!win32::window_placement(c).unwrap().topmost);
    for hwnd in handles {
        destroy_fixture(hwnd);
    }
}
