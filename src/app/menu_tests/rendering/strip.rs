use super::*;

#[test]
#[ignore = "requires a private Windows desktop with disposable fixtures"]
fn desktop_minimized_strip_screenshots() {
    let _settings = crate::app::menu_tests::IsolatedSettings::new();
    let (mut app, handles) = desktop_list::<16>();
    app.windows.retain(|win| win.pid == std::process::id());
    app.view
        .group
        .update(toggle_group::Event::Toggle(ViewMode::Layout));
    app.layout_viewport = Size::new(836., 650.);
    for hwnd in &handles[1..] {
        win32::apply_window_action(*hwnd, WindowAction::Minimize).unwrap();
        let _ = app.sync_window(*hwnd, win32::window_placement(*hwnd));
    }
    app.previews.clear();
    win32::PRINTS.set(0);
    let work = app.capture_previews();
    previews::finish(&mut app, work);
    assert!(app.windows[1..]
        .iter()
        .all(|w| w.state == WindowState::Minimized));
    app.select_window(handles[1], false);
    println!("Native screens {:?}", app.screens);
    let regular = Size::new(1080., 760.);
    fit_strip_view(&mut app, regular);
    assert_eq!(app.previews.requests.len(), handles.len());
    assert_eq!(
        app.previews
            .frames
            .values()
            .filter(|frame| frame.captured)
            .count(),
        1
    );
    assert_eq!(win32::PRINTS.get(), 1);
    assert!(app.windows[1..]
        .iter()
        .all(|win| app.previews.frames[&win.hwnd].source == preview::Source::Icon));
    let generation = app.previews.requests[&handles[1]].generation;
    draw(&app, regular, 1., "native-strip");
    // An unrelated desktop list notification retains the pending icon request.
    // Its completed image must survive too, or the slot shows the fallback forever.
    let icon = app.previews.frames[&handles[1]].list.clone();
    app.previews.retain_windows(&app.windows);
    let work = app.capture_previews();
    previews::finish(&mut app, work);
    assert_eq!(app.previews.frames[&handles[1]].list, icon);
    assert_eq!(app.previews.requests[&handles[1]].generation, generation);
    let original = crate::settings::load();
    assert_eq!(win32::PRINTS.get(), 1);
    let mut compact = original.clone();
    compact.thumb = crate::settings::ThumbnailMode::Compact;
    crate::settings::save(&compact).unwrap();
    app.thumb = ThumbnailMode::Compact;
    let list = app.update(Message::ViewChanged(toggle_group::Event::Toggle(
        ViewMode::List,
    )));
    previews::finish(&mut app, list);
    assert_eq!(
        app.previews.requests[&handles[1]].source,
        preview::Source::Icon
    );
    assert_eq!(app.previews.requests[&handles[1]].generation, generation);
    assert_eq!(win32::PRINTS.get(), 1);
    crate::settings::save(&original).unwrap();
    app.privacy_mode = PrivacyMode::Hidden;
    let layout = app.update(Message::ViewChanged(toggle_group::Event::Toggle(
        ViewMode::Layout,
    )));
    previews::finish(&mut app, layout);
    assert_eq!(win32::PRINTS.get(), 1);
    assert_eq!(app.previews.requests[&handles[1]].generation, generation);
    crate::settings::save(&original).unwrap();
    app.privacy_mode = PrivacyMode::Normal;
    let work = app.capture_previews();
    previews::finish(&mut app, work);
    assert_eq!(win32::PRINTS.get(), 2);
    println!("PrintWindow calls for 15 minimized windows and 1 normal: normal=1 compact=0 hidden=0 normal=1. Icon generation {generation} retained.");
    let slot = app.layout_strips()[0].bounds;
    let point = Point::new(
        (slot.left + crate::layout::strip::LABEL + 24) as f32,
        (slot.top + 73) as f32,
    );
    app.windows[1].title = "Full title • Annual report (revised) — 第二版".into();
    draw_at(
        &app,
        regular,
        1.,
        "strip-hover",
        mouse::Cursor::Available(point),
    );
    app.screens = scenario().screens;
    fit_strip_view(&mut app, regular);
    let slot = app.layout_strips()[0].bounds;
    let point = Point::new(
        (slot.left + crate::layout::strip::LABEL + 16) as f32,
        (slot.top + 19) as f32,
    );
    app.press_strip(app.windows[1].target(), point);
    let _ = app.drag_move_live(50., 120., app.layout_viewport);
    assert!(app.layout_strips()[1].items.is_empty());
    draw(&app, regular, 1., "strip-empty-target");
    let _ = app.drag_end();
    app.scroll_strip(app.screens[0].target(), 1);
    let _ = app.update(Message::Menu(
        app.menu.generation,
        context_menu::Event::Open(app.windows[2].target(), point),
    ));
    draw(&app, regular, 1., "strip-scrolled-menu");
    app.menu.cancel();
    app.strip_offsets.clear();
    app.select_window(handles[1], false);
    for (index, win) in app.windows.iter_mut().enumerate() {
        win.screen = usize::from(index >= 13);
        win.rect.left = app.screens[win.screen].rect.left + 100 + index as i32 * 18;
        win.rect.right = win.rect.left + 480;
    }
    for lang in [Language::ZhCn, Language::ZhTw, Language::En] {
        app.language = lang;
        app.view = ViewSelector::new(lang, app.view.mode(), app.view.theme());
        for dark in [false, true] {
            app.system_dark = dark;
            let name = format!("strip-{lang:?}-dark-{dark}");
            for (size, scale) in [(Size::new(1230., 700.), 1.25), (Size::new(480., 320.), 1.5)] {
                fit_strip_view(&mut app, size);
                let rows = app.layout_strips();
                assert_eq!(rows.len(), 2);
                if size.width < 500. {
                    assert!(rows[0].overflow > 0);
                    app.layout_scroll =
                        (rows[0].bounds.bottom + 4 - app.layout_viewport.height as i32).max(0);
                }
                draw(&app, size, scale, &name);
            }
        }
    }
    app.privacy_mode = PrivacyMode::Hidden;
    let _ = app.capture_previews();
    fit_strip_view(&mut app, regular);
    draw(&app, regular, 1., "strip-private");
    assert!(app
        .previews
        .frames
        .values()
        .all(|frame| frame.source == preview::Source::Icon && !frame.captured));
    assert_eq!(win32::PRINTS.get(), 2);
    for hwnd in handles {
        destroy_fixture(hwnd);
    }
}

fn fit_strip_view(app: &mut App, size: Size) {
    app.layout_viewport = Size::ZERO;
    let mut renderer = iced::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.));
    let mut ui = UserInterface::build(app.view(), size, Cache::default(), &mut renderer);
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
    drop(ui);
    for msg in messages {
        if let Message::LayoutResized(_) = msg {
            let _ = app.update(msg);
        }
    }
    assert!(app.layout_viewport.width > 0.);
}
