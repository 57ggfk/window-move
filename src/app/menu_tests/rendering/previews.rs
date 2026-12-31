use super::*;
use crate::app::preview::{Picture, Source};
use crate::win32::PRINTS;
use iced::futures::executor::block_on_stream;
use iced_runtime::{task, Action};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    DefWindowProcW, GetWindowLongPtrW, LoadIconW, SendMessageW, SetWindowLongPtrW, GWLP_USERDATA,
    GWLP_WNDPROC, ICON_BIG, IDI_INFORMATION, IDI_WARNING, WM_PAINT, WM_PRINTCLIENT, WM_SETICON,
};

// Give each test-owned STATIC distinct colors and a line of disposable text.
unsafe extern "system" fn paint(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    use std::ffi::c_void;
    #[link(name = "gdi32")]
    extern "system" {
        fn GetStockObject(index: i32) -> *mut c_void;
        fn SetDCBrushColor(dc: usize, color: u32) -> u32;
        fn TextOutW(dc: usize, x: i32, y: i32, text: *const u16, length: i32) -> i32;
    }
    #[link(name = "user32")]
    extern "system" {
        fn GetDC(hwnd: HWND) -> usize;
        fn ReleaseDC(hwnd: HWND, dc: usize) -> i32;
        fn FillRect(dc: usize, rect: *const [i32; 4], brush: *mut c_void) -> i32;
    }
    if msg != WM_PAINT && msg != WM_PRINTCLIENT {
        return DefWindowProcW(hwnd, msg, w, l);
    }
    let second = GetWindowLongPtrW(hwnd, GWLP_USERDATA) == 1;
    let dc = if w.0 == 0 { GetDC(hwnd) } else { w.0 };
    let brush = GetStockObject(18);
    for (rect, color) in [
        ([0, 0, 480, 320], if second { 0x483dd4 } else { 0xc57519 }),
        ([130, 40, 460, 300], 0xf5f6f8),
        (
            [150, 80, 440, 180],
            if second { 0x8cb710 } else { 0x289af5 },
        ),
    ] {
        SetDCBrushColor(dc, color);
        FillRect(dc, &rect, brush);
    }
    let text: Vec<_> = "Private fixture 123456".encode_utf16().collect();
    TextOutW(dc, 150, 210, text.as_ptr(), text.len() as i32);
    if w.0 == 0 {
        ReleaseDC(hwnd, dc);
        return DefWindowProcW(hwnd, msg, w, l);
    }
    LRESULT(0)
}

pub(super) fn finish(app: &mut App, work: iced::Task<Message>) {
    if let Some(stream) = task::into_stream(work) {
        for action in block_on_stream(stream) {
            if let Action::Output(message) = action {
                let _ = app.update(message);
            }
        }
    }
}

#[test]
#[ignore = "requires a private Windows desktop with disposable fixtures"]
fn desktop_covered_web_previews_wait_for_paint_and_release_the_manager() {
    use std::time::{Duration, Instant};
    use windows::Win32::UI::WindowsAndMessaging::{
        SetWindowDisplayAffinity, ShowWindow, GWL_EXSTYLE, SW_MAXIMIZE, WDA_EXCLUDEFROMCAPTURE,
        WS_EX_LAYERED, WS_EX_TRANSPARENT,
    };

    let (mut app, [manager, web, native]) = desktop_list();
    win32::add_chromium_fixture(web);
    app.windows.retain(|win| win.hwnd != manager);
    let _ = app.manager_ready(manager);
    let manager = HWND(manager as _);
    unsafe {
        let _ = ShowWindow(manager, SW_MAXIMIZE);
    }
    let style = || unsafe { GetWindowLongPtrW(manager, GWL_EXSTYLE) as u32 };
    let initial = style();
    assert_eq!(initial & (WS_EX_TRANSPARENT | WS_EX_LAYERED).0, 0);
    let placement = win32::window_placement(web).unwrap();
    PRINTS.set(0);
    let before = Instant::now();
    let immediate = app.capture_previews();
    finish(&mut app, immediate);
    assert_eq!(PRINTS.get(), 1, "only the native window is ready");
    assert!(app.previews.frames[&native].captured);
    assert_eq!(style(), initial | WS_EX_TRANSPARENT.0);
    assert_eq!(app.capture_previews().units(), 0);
    assert_eq!(app.check_previews(before).units(), 0);
    let now = Instant::now();
    let ready = app.check_previews(now + Duration::from_millis(400));
    finish(&mut app, ready);
    assert!(app.previews.frames[&web].captured);
    assert_eq!(PRINTS.get(), 2);
    let _ = app.check_previews(now + Duration::from_secs(1));
    assert_eq!(style(), initial);
    assert_eq!(win32::window_placement(web), Some(placement));
    assert_eq!(app.capture_previews().units(), 0);

    app.privacy_mode = PrivacyMode::Glass;
    let work = app.request_previews(Some(web));
    assert_eq!(style(), initial | WS_EX_TRANSPARENT.0);
    app.privacy_mode = PrivacyMode::Hidden;
    let _ = app.capture_previews();
    assert_eq!(style(), initial);
    finish(&mut app, work);
    let late = app.check_previews(Instant::now() + Duration::from_secs(2));
    finish(&mut app, late);
    assert_eq!(PRINTS.get(), 2);

    unsafe { SetWindowDisplayAffinity(HWND(web as _), WDA_EXCLUDEFROMCAPTURE).unwrap() };
    app.privacy_mode = PrivacyMode::Normal;
    let blocked = app.request_previews(Some(web));
    finish(&mut app, blocked);
    assert_eq!(style(), initial);
    assert!(!app.previews.frames[&web].captured);
    assert_eq!(PRINTS.get(), 2);
    // Layered windows would pass input through. A pre-existing paint style
    // belongs to the host, even when setting a new bit would otherwise work.
    for existing in [WS_EX_LAYERED, WS_EX_TRANSPARENT] {
        let current = initial | existing.0;
        unsafe { SetWindowLongPtrW(manager, GWL_EXSTYLE, current as isize) };
        assert_eq!(style(), current);
        assert!(win32::PreviewOcclusion::begin(manager.0 as usize).is_none());
        assert_eq!(style(), current);
    }
    for hwnd in [native, web, manager.0 as usize] {
        destroy_fixture(hwnd);
    }
}

#[test]
#[ignore = "requires a private Windows desktop with disposable fixtures"]
fn desktop_tray_suspension_cancels_prints_until_the_same_manager_returns() {
    let (mut app, [manager, target]) = desktop_list();
    let _ = app.manager_ready(manager);
    app.windows.retain(|w| w.hwnd == target);
    PRINTS.set(0);
    let visible = app.capture_previews();
    finish(&mut app, visible);
    assert_eq!(PRINTS.get(), 1);

    let queued = app.request_previews(Some(target));
    assert!(win32::set_manager_visible(manager, false));
    app.suspend_manager();
    finish(&mut app, queued);
    assert_eq!(app.request_previews(Some(target)).units(), 0);
    assert_eq!(PRINTS.get(), 1);
    let blank = draw(&app, Size::new(480., 320.), 1., "tray-hidden");
    assert!(blank.chunks_exact(4).all(|pixel| pixel == &blank[..4]));

    let resumed = app.update(Message::Tray(win32::tray::TrayEvent::Show));
    assert_eq!(app.manager_hwnd, manager);
    assert!(win32::window_placement(manager).is_some());
    // Only execute queued capture work for this test's target.
    app.windows.retain(|w| w.hwnd == target);
    app.previews.retain_windows(&app.windows);
    finish(&mut app, resumed);
    assert_eq!(PRINTS.get(), 2);
    assert!(app.previews.frames.contains_key(&target));
    assert_ne!(draw(&app, Size::new(480., 320.), 1., "tray-resumed"), blank);
    destroy_fixture(target);
    destroy_fixture(manager);
}

#[test]
#[ignore = "requires a private Windows desktop with disposable fixtures"]
fn desktop_glass_and_compact_use_only_the_requested_source() {
    let _settings = crate::app::menu_tests::IsolatedSettings::new();
    let (mut app, handles) = desktop_list::<2>();
    for (i, hwnd) in handles.into_iter().enumerate() {
        let hwnd = HWND(hwnd as _);
        unsafe {
            let icon = LoadIconW(None, [IDI_INFORMATION, IDI_WARNING][i]).unwrap();
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, i as isize);
            SetWindowLongPtrW(hwnd, GWLP_WNDPROC, paint as *const () as isize);
            SendMessageW(
                hwnd,
                WM_SETICON,
                Some(WPARAM(ICON_BIG as usize)),
                Some(LPARAM(icon.0 as isize)),
            );
            SendMessageW(hwnd, WM_PAINT, None, None);
        }
        app.windows[i].rect = Rect {
            left: 80 + 760 * i as i32,
            top: 90,
            right: 800 + 760 * i as i32,
            bottom: 570,
        };
    }
    app.windows[0].topmost = true;
    app.layout_viewport = Size::new(852., 640.);
    let size = Size::new(1080., 600.);
    let mut counts = Vec::new();
    for (name, config, thumb) in [
        ("normal", "", ThumbnailMode::Large),
        ("hidden", "privacy_mode=true", ThumbnailMode::Large),
        (
            "glass",
            "privacy_mode=true\nfrosted_glass=true",
            ThumbnailMode::Large,
        ),
        ("compact", "", ThumbnailMode::Compact),
    ] {
        app.privacy_mode = crate::settings::Settings::parse(config).privacy_mode;
        app.thumb = thumb;
        app.previews.clear();
        app.view
            .group
            .update(toggle_group::Event::Toggle(ViewMode::List));
        PRINTS.set(0);
        let work = app.capture_previews();
        finish(&mut app, work);
        counts.push((name, PRINTS.get()));
        if name == "hidden" {
            for hwnd in handles {
                let frame = &app.previews.frames[&hwnd];
                assert!(!frame.captured);
                assert!(matches!(
                    Source::Hidden.picture(Some(frame), ViewMode::List),
                    Picture::Placeholder { icon: Some(_) }
                ));
            }
        }
        if name == "compact" {
            let mut icons = Vec::new();
            for hwnd in handles {
                let icon = &app.previews.frames[&hwnd];
                assert_eq!(icon.source, Source::Icon);
                let iced::widget::image::Handle::Rgba {
                    width,
                    height,
                    pixels,
                    ..
                } = icon.icon.as_ref().expect("missing application icon")
                else {
                    panic!("missing application icon");
                };
                assert!(*width <= 32 && *height <= 32);
                assert_eq!(pixels.len(), *width as usize * *height as usize * 4);
                assert!(pixels.chunks_exact(4).any(|pixel| pixel[3] == 0));
                assert!(pixels.chunks_exact(4).any(|pixel| pixel[3] == 255));
                icons.push(pixels.as_ref());
            }
            assert_ne!(icons[0], icons[1]);
        }
        if name == "glass" {
            for hwnd in handles {
                let frame = &app.previews.frames[&hwnd];
                assert!(frame.captured);
                assert_eq!(frame.source, Source::Glass);
                assert_eq!(frame.list, frame.layout);
            }
        }
        for mode in [ViewMode::List, ViewMode::Layout] {
            if mode == ViewMode::Layout && thumb == ThumbnailMode::Compact {
                continue;
            }
            app.view.group.update(toggle_group::Event::Toggle(mode));
            for (dark, scale) in [(false, 1.), (true, 1.5)] {
                app.system_dark = dark;
                draw(&app, size, scale, &format!("{name}-{mode:?}-{dark}"));
            }
        }
    }
    // Exercise the same controls as the toolbar and preferences panel.
    if crate::settings::path().starts_with(std::env::current_dir().unwrap().join("target")) {
        let _ = std::fs::remove_file(crate::settings::path());
        let tmp = crate::settings::path().with_extension("txt.tmp");
        if tmp.is_dir() {
            let _ = std::fs::remove_dir_all(&tmp);
        } else {
            let _ = std::fs::remove_file(&tmp);
        }
        for mode in [PrivacyMode::Hidden, PrivacyMode::Glass, PrivacyMode::Normal] {
            let work = app.update(Message::PrivacySelected(mode));
            finish(&mut app, work);
            assert_eq!(crate::settings::load().privacy_mode, mode);
            assert_eq!(app.preview_source(), Source::Icon);
        }
        for scale in [1.25, 1.5, 2.] {
            let work = app.update(Message::DisplayScale(scale));
            finish(&mut app, work);
            let iced::widget::image::Handle::Rgba {
                width,
                height,
                pixels,
                ..
            } = app.previews.frames[&handles[0]]
                .icon
                .as_ref()
                .expect("missing scaled icon")
            else {
                panic!("missing scaled icon");
            };
            assert!(*width <= (32. * scale) as u32);
            assert!(*height <= (32. * scale) as u32);
            assert_eq!(pixels.len(), *width as usize * *height as usize * 4);
        }
        assert_eq!(PRINTS.get(), 0);
        let layout = app.update(Message::ViewChanged(toggle_group::Event::Toggle(
            ViewMode::Layout,
        )));
        finish(&mut app, layout);
        assert_eq!(PRINTS.get(), 2);
        let list = app.update(Message::ViewChanged(toggle_group::Event::Toggle(
            ViewMode::List,
        )));
        finish(&mut app, list);
        assert_eq!(app.previews.frames[&handles[0]].source, Source::Icon);
        let small = app.update(Message::ThumbnailModeSelected(ThumbnailMode::Small));
        finish(&mut app, small);
        assert_eq!(PRINTS.get(), 4);
        let icons = app.update(Message::ThumbnailMode(ThumbnailMode::Compact));
        finish(&mut app, icons);
        assert_eq!(PRINTS.get(), 4);
    }
    for hwnd in handles {
        destroy_fixture(hwnd);
    }
    eprintln!("PrintWindow calls per mode: {counts:?}");
    assert_eq!(
        counts,
        [("normal", 2), ("hidden", 0), ("glass", 2), ("compact", 0)]
    );
}

#[test]
#[ignore = "requires a private Windows desktop with disposable fixtures"]
fn desktop_glass_cancels_queued_work_and_respects_capture_protection() {
    let _settings = crate::app::menu_tests::IsolatedSettings::new();
    use windows::Win32::UI::WindowsAndMessaging::{
        SetWindowDisplayAffinity, WDA_EXCLUDEFROMCAPTURE,
    };
    let (mut app, [first, second]) = desktop_list();
    PRINTS.set(0);
    let queued = app.capture_previews();
    app.privacy_mode = PrivacyMode::Glass;
    let glass = app.capture_previews();
    finish(&mut app, queued);
    assert!(app.previews.frames.is_empty());
    assert_eq!(PRINTS.get(), 0);
    app.privacy_mode = PrivacyMode::Hidden;
    let _ = app.capture_previews();
    finish(&mut app, glass);
    assert_eq!(PRINTS.get(), 0);
    assert!(app.previews.frames.is_empty());

    app.privacy_mode = PrivacyMode::Glass;
    app.ignore_rules = crate::ignore::parse_rules("title:MenuFixture1");
    let work = app.capture_previews();
    finish(&mut app, work);
    assert!(app.previews.frames[&first].captured);
    assert!(!app.previews.requests.contains_key(&second));
    assert_eq!(PRINTS.get(), 1);
    unsafe { SetWindowDisplayAffinity(HWND(first as _), WDA_EXCLUDEFROMCAPTURE).unwrap() };
    let work = app.request_previews(Some(first));
    assert!(!app.previews.frames.contains_key(&first));
    finish(&mut app, work);
    assert_eq!(PRINTS.get(), 1);
    assert!(!app.previews.frames[&first].captured);
    assert_eq!(
        Source::Glass.picture(Some(&app.previews.frames[&first]), ViewMode::List),
        Picture::Placeholder {
            icon: app.previews.frames[&first].icon.as_ref()
        }
    );
    destroy_fixture(first);
    destroy_fixture(second);
}

#[test]
fn glass_and_icons_never_display_mismatched_or_late_frames() {
    let mut app = scenario();
    let _ = app.capture_previews();
    let original = app.previews.generation;
    let raw = Preview {
        source: Source::Normal,
        list: iced::widget::image::Handle::from_rgba(1, 1, vec![255; 4]),
        layout: iced::widget::image::Handle::from_rgba(1, 1, vec![255; 4]),
        captured: true,
        icon: None,
    };
    app.previews.accept(11, original, raw.clone());
    for source in [Source::Glass, Source::Hidden, Source::Icon] {
        for view in [ViewMode::List, ViewMode::Layout] {
            assert_eq!(source.picture(Some(&raw), view), source.picture(None, view));
        }
    }
    app.privacy_mode = PrivacyMode::Glass;
    let _ = app.capture_previews();
    app.previews.accept(11, original, raw.clone());
    app.previews.accept(11, app.previews.generation, raw);
    assert!(app.previews.frames.is_empty());
    let current = app.previews.generation;
    app.windows[0].pid += 1;
    app.windows.pop();
    app.previews.retain_windows(&app.windows);
    assert!(app.previews.requests.is_empty());
    let _ = app.capture_previews();
    assert_ne!(app.previews.requests[&11].generation, current);
}

#[test]
fn list_resumes_before_the_first_layout_resize() {
    let mut app = scenario();
    app.layout_viewport = Size::ZERO;
    app.privacy_mode = PrivacyMode::Glass;
    app.thumb = ThumbnailMode::Compact;
    let icons = app.capture_previews();
    assert!(icons.units() > 0);
    let _ = app.update(Message::ViewChanged(toggle_group::Event::Toggle(
        ViewMode::Layout,
    )));
    // A change in preferences can precede the canvas' first resize event.
    app.thumb = ThumbnailMode::Large;
    let _ = app.capture_previews();
    let work = app.update(Message::ViewChanged(toggle_group::Event::Toggle(
        ViewMode::List,
    )));
    assert_eq!(app.preview_source(), Source::Glass);
    assert!(work.units() > 0);
    assert_eq!(app.previews.requests.len(), app.windows.len());
}

#[test]
#[ignore = "requires a private Windows desktop with disposable fixtures"]
fn desktop_glass_rechecks_changed_titles_against_current_rules() {
    let _settings = crate::app::menu_tests::IsolatedSettings::new();
    use windows::core::w;
    use windows::Win32::UI::WindowsAndMessaging::SetWindowTextW;
    let (mut app, [hwnd]) = desktop_list();
    app.privacy_mode = PrivacyMode::Glass;
    app.ignore_rules = crate::ignore::parse_rules("title:secret");
    PRINTS.set(0);
    let queued = app.capture_previews();
    unsafe { SetWindowTextW(HWND(hwnd as _), w!("Secret fixture")).unwrap() };
    finish(&mut app, queued);
    assert_eq!(PRINTS.get(), 0);
    assert!(!app.previews.frames[&hwnd].captured);

    let retry = app.request_previews(Some(hwnd));
    unsafe { SetWindowTextW(HWND(hwnd as _), w!("Allowed fixture")).unwrap() };
    finish(&mut app, retry);
    destroy_fixture(hwnd);
    assert_eq!(PRINTS.get(), 1);
    assert!(app.previews.frames[&hwnd].captured);
}

#[test]
fn privacy_and_icon_choices_have_three_translations() {
    for key in [
        "minimized_strip",
        "minimized_drop",
        "privacy_title",
        "privacy_normal",
        "privacy_glass",
        "privacy_hidden",
        "privacy_hint",
        "glass_blur",
        "glass_blur_hint",
        "hide_drag_thumbnail",
        "hide_drag_thumbnail_hint",
        "preview_unavailable",
        "untitled_window",
        "privacy_saved",
        "privacy_error",
        "thumb_large",
        "thumb_small",
        "thumb_compact",
    ] {
        let en = crate::i18n::tr(Language::En, key);
        assert!(!en.is_empty() && en != key);
        for lang in [Language::ZhCn, Language::ZhTw] {
            let label = crate::i18n::tr(lang, key);
            assert!(!label.is_empty() && label != en, "{key}");
        }
    }
    for (mode, lang) in [
        (LanguageMode::SimplifiedChinese, Language::ZhCn),
        (LanguageMode::TraditionalChinese, Language::ZhTw),
        (LanguageMode::English, Language::En),
    ] {
        let mut app = scenario();
        app.apply_choices(mode, ThemeMode::System);
        assert_eq!(app.language, lang);
        app.thumb = ThumbnailMode::Compact;
        app.privacy_mode = PrivacyMode::Glass;
        app.settings = Some(view::Section::ForegroundHotKey);
        if std::env::var_os("WM_UI_SHOTS").is_some() {
            draw(
                &app,
                Size::new(1080., 1080.),
                1.,
                &format!("privacy-{lang:?}"),
            );
        }
    }
}

#[test]
#[ignore = "requires a private Windows desktop with disposable fixtures"]
fn desktop_scale_and_compact_refresh_only_icons_without_printing() {
    use windows::Win32::UI::WindowsAndMessaging::{
        SetWindowDisplayAffinity, WDA_EXCLUDEFROMCAPTURE,
    };
    let _settings = crate::app::menu_tests::IsolatedSettings::new();
    let (mut app, [blocked, minimized]) = desktop_list::<2>();
    win32::apply_window_action(minimized, WindowAction::Minimize).unwrap();
    let _ = app.sync_window(minimized, win32::window_placement(minimized));
    assert_eq!(app.windows[1].state, WindowState::Minimized);
    unsafe {
        SetWindowDisplayAffinity(HWND(blocked as _), WDA_EXCLUDEFROMCAPTURE).unwrap();
    }
    app.thumb = ThumbnailMode::Large;
    app.privacy_mode = PrivacyMode::Normal;
    app.display_scale = 1.0;
    app.previews.clear();
    PRINTS.set(0);
    let work = app.capture_previews();
    finish(&mut app, work);
    assert_eq!(PRINTS.get(), 0);
    assert_eq!(app.previews.frames[&blocked].source, Source::Normal);
    assert!(!app.previews.frames[&blocked].captured);
    assert_eq!(app.previews.frames[&minimized].source, Source::Icon);
    assert!(!app.previews.frames[&minimized].captured);

    let mut blocked_generation = app.previews.requests[&blocked].generation;
    let mut minimized_generation = app.previews.requests[&minimized].generation;
    for scale in [1.25, 1.5, 2.0] {
        let work = app.update(Message::DisplayScale(scale));
        finish(&mut app, work);
        assert_eq!(PRINTS.get(), 0, "scale {scale} printed a frame");
        assert_ne!(
            app.previews.requests[&blocked].generation, blocked_generation,
            "failed normal row did not refresh its icon at {scale}x"
        );
        assert_ne!(
            app.previews.requests[&minimized].generation, minimized_generation,
            "minimized row did not refresh its icon at {scale}x"
        );
        blocked_generation = app.previews.requests[&blocked].generation;
        minimized_generation = app.previews.requests[&minimized].generation;
    }

    let work = app.update(Message::DisplayScale(1.0));
    finish(&mut app, work);
    assert_eq!(PRINTS.get(), 0);
    let compact = app.update(Message::ThumbnailModeSelected(ThumbnailMode::Compact));
    finish(&mut app, compact);
    assert_eq!(PRINTS.get(), 0);
    for hwnd in [blocked, minimized] {
        assert_eq!(app.previews.frames[&hwnd].source, Source::Icon);
        assert_eq!(app.previews.requests[&hwnd].source, Source::Icon);
    }
    let generation = app.previews.requests[&blocked].generation;
    let work = app.update(Message::DisplayScale(2.0));
    finish(&mut app, work);
    assert_eq!(PRINTS.get(), 0);
    assert_ne!(app.previews.requests[&blocked].generation, generation);
    destroy_fixture(blocked);
    destroy_fixture(minimized);
}

#[test]
#[ignore = "requires a private Windows desktop with disposable fixtures"]
fn desktop_privacy_revoked_after_print_drops_pending_and_old_content() {
    use windows::Win32::UI::WindowsAndMessaging::{
        SetWindowDisplayAffinity, WDA_EXCLUDEFROMCAPTURE, WDA_NONE,
    };
    let _settings = crate::app::menu_tests::IsolatedSettings::new();
    let (mut app, [hwnd]) = desktop_list();
    for mode in [PrivacyMode::Glass, PrivacyMode::Normal] {
        app.privacy_mode = mode;
        PRINTS.set(0);
        let initial = app.capture_previews();
        finish(&mut app, initial);
        let first = app.previews.frames[&hwnd].list.clone();
        let replacement = app.request_previews(Some(hwnd));
        let message = block_on_stream(task::into_stream(replacement).unwrap())
            .find_map(|action| match action {
                Action::Output(message) => Some(message),
                _ => None,
            })
            .unwrap();
        assert_eq!(PRINTS.get(), 2);
        if mode == PrivacyMode::Glass {
            assert_eq!(app.previews.frames[&hwnd].list, first);
        }
        unsafe { SetWindowDisplayAffinity(HWND(hwnd as _), WDA_EXCLUDEFROMCAPTURE).unwrap() };
        let icons = app.update(message.clone());
        assert!(app.previews.frames.get(&hwnd).is_none_or(|p| !p.captured));
        finish(&mut app, icons);
        assert!(!app.previews.frames[&hwnd].captured);
        unsafe { SetWindowDisplayAffinity(HWND(hwnd as _), WDA_NONE).unwrap() };
        let _ = app.update(message);
        assert!(!app.previews.frames[&hwnd].captured);
        assert_eq!(PRINTS.get(), 2);
    }
    destroy_fixture(hwnd);
}

#[test]
#[ignore = "requires a private Windows desktop with disposable fixtures"]
fn desktop_cli_thumbs_honors_legacy_privacy_glass_and_ignore_rules() {
    let _settings = crate::app::menu_tests::IsolatedSettings::new();
    let (app, [first, second]) = desktop_list();
    let windows = win32::enumerate_windows(0, &app.screens);
    assert_eq!(windows.len(), 2);
    assert!(windows.iter().all(|w| [first, second].contains(&w.hwnd)));
    let legacy = crate::settings::path();
    std::fs::create_dir_all(legacy.parent().unwrap()).unwrap();
    for (config, expected) in [
        ("privacy_mode=true", 0),
        (
            "privacy_mode=true\nfrosted_glass=true\nignore_rules=title:MenuFixture1",
            1,
        ),
        ("privacy_mode=false", 2),
    ] {
        std::fs::write(&legacy, config).unwrap();
        PRINTS.set(0);
        assert!(crate::cli::dispatch(&["thumbs".into()]));
        assert_eq!(PRINTS.get(), expected);
    }
    destroy_fixture(second);
    destroy_fixture(first);
}

#[test]
#[ignore = "requires a private Windows desktop with disposable fixtures"]
fn desktop_glass_watcher_settles_then_revokes_a_stationary_frame() {
    use crate::app::{menu_tests::hidden::next_watch_event, tracking::WatchDesktop};
    use windows::Win32::UI::WindowsAndMessaging::{
        SetWindowDisplayAffinity, SetWindowPos, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER,
        WDA_EXCLUDEFROMCAPTURE,
    };
    let _settings = crate::app::menu_tests::IsolatedSettings::new();
    let (mut app, [hwnd]) = desktop_list();
    app.privacy_mode = PrivacyMode::Glass;
    let initial = app.capture_previews();
    finish(&mut app, initial);
    let mut watcher = WatchDesktop::new(&app).run();
    assert!(matches!(
        next_watch_event(&mut watcher),
        Message::DesktopBaseline(_)
    ));
    PRINTS.set(0);
    for i in 1..=4 {
        unsafe {
            SetWindowPos(
                HWND(hwnd as _),
                None,
                64 + 4 * i,
                64 + i,
                0,
                0,
                SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOSIZE,
            )
            .unwrap()
        };
        loop {
            let event = next_watch_event(&mut watcher);
            let moved = matches!(
                &event, Message::DesktopChanged { placements, .. }
                if placements.iter().any(|(target, _)| target.hwnd == hwnd)
            );
            let work = app.update(event);
            finish(&mut app, work);
            assert!(app.previews.frames[&hwnd].captured);
            assert_eq!(PRINTS.get(), 0);
            if moved {
                break;
            }
        }
    }
    for _ in 0..4 {
        let work = app.update(next_watch_event(&mut watcher));
        finish(&mut app, work);
        if PRINTS.get() > 0 {
            break;
        }
    }
    assert_eq!(PRINTS.get(), 1);
    let pending = app.request_previews(Some(hwnd));
    let _ = app.update(Message::CheckPreviews(
        std::time::Instant::now() + std::time::Duration::from_secs(2),
    ));
    assert!(!app.previews.frames.contains_key(&hwnd));
    finish(&mut app, pending);
    assert!(app.previews.frames[&hwnd].captured);
    unsafe { SetWindowDisplayAffinity(HWND(hwnd as _), WDA_EXCLUDEFROMCAPTURE).unwrap() };
    let icons = app.update(next_watch_event(&mut watcher));
    assert!(!app.previews.frames.contains_key(&hwnd));
    finish(&mut app, icons);
    assert!(!app.previews.frames[&hwnd].captured);
    assert_eq!(PRINTS.get(), 2);
    drop(watcher);
    destroy_fixture(hwnd);
}

#[test]
fn hidden_previews_render_title_while_failures_keep_status_in_both_views() {
    let mut app = scenario();
    app.selected = None;
    app.windows.truncate(1);
    app.screens.truncate(1);
    app.windows[0].rect = Rect {
        left: 120,
        top: 160,
        right: 1200,
        bottom: 800,
    };
    app.windows[0].title = "Quarterly report".into();
    app.windows[0].program = "editor.exe".into();
    app.thumb = ThumbnailMode::Large;
    let size = Size::new(980., 580.);
    app.layout_viewport = Size::new(720., 480.);
    for mode in [PrivacyMode::Hidden, PrivacyMode::Glass] {
        app.privacy_mode = mode;
        let source = app.preview_source();
        let handle = iced::widget::image::Handle::from_rgba(1, 1, vec![255, 0, 128, 255]);
        let failed = Preview {
            source: if mode == PrivacyMode::Hidden {
                Source::Icon
            } else {
                source
            },
            list: handle.clone(),
            layout: handle,
            captured: false,
            icon: None,
        };
        app.previews.frames.insert(11, failed.clone());
        assert_eq!(
            source.status(Some(&failed)),
            (mode == PrivacyMode::Glass).then_some("preview_unavailable")
        );
        for view in [ViewMode::List, ViewMode::Layout] {
            for (language, dark) in [
                (Language::ZhCn, false),
                (Language::ZhTw, true),
                (Language::En, false),
            ] {
                app.language = language;
                app.view = ViewSelector::new(language, view, app.view.theme());
                app.system_dark = dark;
                let pixels = draw(
                    &app,
                    size,
                    1.,
                    &format!("status-{mode:?}-{view:?}-{language:?}"),
                );
                assert!(!pixels.chunks_exact(4).any(|p| p == [255, 0, 128, 255]));
            }
        }
    }

    app.privacy_mode = PrivacyMode::Hidden;
    let handle = iced::widget::image::Handle::from_rgba(1, 1, vec![255, 0, 128, 255]);
    app.previews.frames.insert(
        11,
        Preview {
            source: Source::Icon,
            list: handle.clone(),
            layout: handle.clone(),
            captured: false,
            icon: None,
        },
    );
    app.language = Language::En;
    app.view = ViewSelector::new(Language::En, ViewMode::Layout, app.view.theme());
    app.windows[0].title = "First hidden title".into();
    let first = draw(&app, size, 1., "hidden-title-first");
    app.windows[0].title = "Second hidden title".into();
    let second = draw(&app, size, 1., "hidden-title-second");
    assert_ne!(
        first, second,
        "layout hidden preview did not draw its title"
    );

    app.windows[0].title.clear();
    app.windows[0].program.clear();
    let mut fallbacks = Vec::new();
    for language in [Language::ZhCn, Language::ZhTw, Language::En] {
        app.language = language;
        app.view = ViewSelector::new(language, ViewMode::Layout, app.view.theme());
        fallbacks.push(draw(
            &app,
            size,
            1.,
            &format!("hidden-empty-title-{language:?}"),
        ));
    }
    assert_ne!(
        fallbacks[0], fallbacks[2],
        "empty title fallback was not localized"
    );

    app.privacy_mode = PrivacyMode::Glass;
    app.language = Language::En;
    app.view = ViewSelector::new(Language::En, ViewMode::Layout, app.view.theme());
    app.windows[0].title = "First failed title".into();
    app.previews.frames.insert(
        11,
        Preview {
            source: Source::Glass,
            list: handle.clone(),
            layout: handle,
            captured: false,
            icon: None,
        },
    );
    let first = draw(&app, size, 1., "glass-failure-first");
    app.windows[0].title = "Second failed title".into();
    let second = draw(&app, size, 1., "glass-failure-second");
    let first_difference = first
        .chunks_exact(4)
        .zip(second.chunks_exact(4))
        .position(|(left, right)| left != right);
    assert_eq!(
        first_difference, None,
        "glass failure drew the hidden title"
    );
}

#[test]
fn hidden_layout_cards_place_icon_and_title_centered_inside_the_titlebar() {
    let icon = transparent_icon(32, 2, MAGENTA);
    let size = Size::new(1040., 640.);
    for (dark, scale) in [(false, 1.0), (true, 1.5)] {
        let mut app = layout_placeholder_app(dark);
        app.privacy_mode = PrivacyMode::Hidden;
        app.display_scale = scale;
        app.windows[0].title = "REPORT WINDOW".into();
        app.windows[1].title = "DESIGN REVIEW DOCUMENT WITH A LONG SUFFIX".into();
        app.windows[2].title = "FIXTURE EDITOR".into();
        app.windows[1].topmost = true;
        for win in &app.windows {
            app.previews
                .frames
                .insert(win.hwnd, icon_preview(Some(icon.clone())));
        }
        let rgba = render_layout_canvas(
            &app,
            size,
            scale,
            &format!("hidden-titlebar-{dark}-{scale}"),
        );
        let titles: Vec<String> = app.windows.iter().map(|win| win.title.clone()).collect();
        for win in &mut app.windows {
            win.title = "M".into();
        }
        let short = render_layout_canvas(
            &app,
            size,
            scale,
            &format!("hidden-titlebar-short-{dark}-{scale}"),
        );
        let pixels = Size::new(
            (size.width * scale).round() as u32,
            (size.height * scale).round() as u32,
        );
        let geo = app.layout_geo().0;
        for (index, win) in app.windows.iter().enumerate() {
            let card = crate::layout::layout_card_rect(win, &geo);
            let card_size = Size::new(card.width() as f32, card.height() as f32);
            let placement = preview::layout_icon_placement(card_size);
            let bar_height =
                preview::titlebar_height((card.height() as f32 - 4.0).max(0.0), placement);
            let bar_top = (card.top as f32 + 2.0) * scale;
            let bar_bottom = bar_top + bar_height * scale;
            let bar_center = (bar_top + bar_bottom) / 2.0;
            let region = (
                (card.left as f32 * scale).round().max(0.0) as u32,
                (card.top as f32 * scale).round().max(0.0) as u32,
                (card.right as f32 * scale).round().min(pixels.width as f32) as u32,
                (card.bottom as f32 * scale)
                    .round()
                    .min(pixels.height as f32) as u32,
            );
            let icon = magenta_bounds(&rgba, pixels, region)
                .unwrap_or_else(|| panic!("dark={dark} scale={scale} card {index}: missing icon"));
            let (_, icon_center_y) = bounds_center(icon);
            assert!(
                icon.1 as f32 >= bar_top - 2.0 * scale
                    && icon.3 as f32 <= bar_bottom + 2.0 * scale,
                "dark={dark} scale={scale} card {index} ({}): icon {icon:?} left titlebar {bar_top}..{bar_bottom}",
                titles[index]
            );
            assert!(
                (icon_center_y - bar_center).abs() <= 2.5 * scale,
                "dark={dark} scale={scale} card {index}: icon center y {icon_center_y} vs titlebar center {bar_center}"
            );
            let title = changed_bounds(&rgba, &short, pixels, region)
                .unwrap_or_else(|| panic!("dark={dark} scale={scale} card {index}: missing title"));
            let (_, title_center_y) = bounds_center(title);
            assert!(
                title.1 as f32 >= bar_top - 2.0 * scale
                    && title.3 as f32 <= bar_bottom + 2.0 * scale,
                "dark={dark} scale={scale} card {index} ({}): title {title:?} left titlebar {bar_top}..{bar_bottom}",
                titles[index]
            );
            assert!(
                (title_center_y - bar_center).abs() <= 3.5 * scale,
                "dark={dark} scale={scale} card {index}: title center y {title_center_y} vs titlebar center {bar_center}"
            );
            assert!(
                title.0 > icon.2,
                "dark={dark} scale={scale} card {index}: title {title:?} overlaps icon {icon:?}"
            );
            assert!(
                title.2 < region.2 && title.3 < region.3,
                "dark={dark} scale={scale} card {index}: title {title:?} escaped {region:?}"
            );
        }
        let card = crate::layout::layout_card_rect(&app.windows[1], &geo);
        let region = (
            (card.left as f32 * scale).round() as u32,
            (card.top as f32 * scale).round() as u32,
            (card.right as f32 * scale).round() as u32,
            (card.bottom as f32 * scale).round() as u32,
        );
        let pin = red_bounds(&rgba, pixels, region).expect("missing hidden topmost pin");
        let title =
            changed_bounds(&rgba, &short, pixels, region).expect("missing topmost hidden title");
        assert!(
            title.2 < pin.0 || title.0 > pin.2 || title.3 < pin.1 || title.1 > pin.3,
            "dark={dark} scale={scale}: topmost title {title:?} overlaps pin {pin:?}"
        );
    }
}

#[test]
#[ignore = "requires a private Windows desktop with disposable fixtures"]
fn desktop_glass_uses_the_current_slider_value_when_a_capture_finishes() {
    let _settings = crate::app::menu_tests::IsolatedSettings::new();
    let (mut app, [hwnd]) = desktop_list();
    app.privacy_mode = PrivacyMode::Glass;
    app.glass_blur = win32::GLASS_BLUR_MIN;
    PRINTS.set(0);
    let pending = app.capture_previews();
    let changed = app.update(Message::GlassBlurChanged(win32::GLASS_BLUR_MAX));
    finish(&mut app, changed);
    finish(&mut app, pending);
    destroy_fixture(hwnd);
    assert_eq!(PRINTS.get(), 1);
    assert_eq!(app.glass_blur, win32::GLASS_BLUR_MAX);
    let grid = &app.previews.grids[&hwnd];
    let (_, _, mut expected) = grid.filter(win32::GlassParams::for_blur(app.glass_blur));
    for pixel in expected.chunks_exact_mut(4) {
        pixel.swap(0, 2);
    }
    let frame = &app.previews.frames[&hwnd];
    assert_eq!(frame.layout, frame.list);
    let iced::widget::image::Handle::Rgba { pixels, .. } = &frame.list else {
        panic!("missing glass frame");
    };
    assert!(pixels.as_ref() == expected, "stale blur on new frame");
}

#[test]
#[ignore = "requires a private Windows desktop with disposable fixtures"]
fn desktop_drag_thumbnail_follows_the_switch_and_rejects_stale_frames() {
    use windows::Win32::UI::WindowsAndMessaging::{
        SetWindowDisplayAffinity, WDA_EXCLUDEFROMCAPTURE, WDA_NONE,
    };
    let _settings = IsolatedSettings::new();
    let (fixture, [hwnd]) = desktop_list();
    let viewport = Size::new(840., 600.);
    for mode in [PrivacyMode::Normal, PrivacyMode::Glass] {
        for show in [false, true] {
            let mut app = App::new(&["layout".into()]);
            if app.show_cross_screen_drag_thumbnail != show {
                app.settings = Some(view::Section::ForegroundHotKey);
                let _ = app.dispatch(Message::ToggleDragThumbnail);
            }
            assert_eq!(app.show_cross_screen_drag_thumbnail, show);
            app.windows = fixture.windows.clone();
            let screen = fixture.screens[app.windows[0].screen].clone();
            app.windows[0].screen = 0;
            app.screens = vec![screen];
            let mut other = app.screens[0].clone();
            other.monitor = usize::MAX;
            other.primary = false;
            other.rect.left = app.screens[0].rect.right;
            other.rect.right = other.rect.left + app.screens[0].rect.width();
            app.screens.push(other);
            app.layout_viewport = viewport;
            app.privacy_mode = mode;
            let initial = app.capture_previews();
            finish(&mut app, initial);
            let original = app.previews.frames[&hwnd].clone();
            assert!(original.captured);
            let old = app.previews.requests[&hwnd].generation;
            PRINTS.set(0);
            let geo = app.layout_geo().0;
            let card = crate::layout::layout_card_rect(&app.windows[0], &geo);
            let x = (card.left + 20) as f32;
            let y = (card.top + 20) as f32;
            app.drag_start(hwnd, x, y, viewport);
            let mut placement = win32::window_placement(hwnd).unwrap();
            let _ = app.drag_move(x + 6., y, viewport, |_, _| Ok(placement));
            assert_eq!(app.previews.frames[&hwnd].layout, original.layout);
            placement.monitor = usize::MAX;
            placement.rect.left += app.screens[0].rect.width();
            placement.rect.right += app.screens[0].rect.width();
            let target_x = x + (geo.screen_rects[1].left - geo.screen_rects[0].left) as f32;
            let work = app.drag_move(target_x, y, viewport, |_, _| Ok(placement));
            assert_eq!(work.units(), 0);
            assert_eq!(app.previews.frames.contains_key(&hwnd), show);
            assert_eq!(
                app.previews.grids.contains_key(&hwnd),
                show && mode == PrivacyMode::Glass
            );
            assert!(!app.previews.accept(hwnd, old, original.clone()));
            assert_eq!(app.capture_previews().units(), 0);
            assert_eq!(PRINTS.get(), 0);
            if show {
                assert_eq!(app.previews.frames[&hwnd].layout, original.layout);
            }
            let work = app.update(Message::DragEnd);
            finish(&mut app, work);
            assert_eq!(PRINTS.get(), 1);
            assert_ne!(app.previews.frames[&hwnd].layout, original.layout);
            if show {
                app.drag_start(hwnd, x, y, viewport);
                placement = win32::window_placement(hwnd).unwrap();
                unsafe {
                    SetWindowDisplayAffinity(HWND(hwnd as _), WDA_EXCLUDEFROMCAPTURE).unwrap()
                };
                let _ = app.drag_move(x + 10., y, viewport, |_, _| Ok(placement));
                assert!(!app.previews.frames.contains_key(&hwnd));
                assert!(!app.previews.grids.contains_key(&hwnd));
                unsafe { SetWindowDisplayAffinity(HWND(hwnd as _), WDA_NONE).unwrap() };
                let refresh = app.drag_end();
                finish(&mut app, refresh);
                assert!(app.previews.frames[&hwnd].captured);
                app.drag_start(hwnd, x, y, viewport);
                placement.monitor = usize::MAX;
                placement.rect.right += 100;
                let _ = app.drag_move(target_x, y, viewport, |_, _| Ok(placement));
                assert!(!app.previews.frames.contains_key(&hwnd));
            }
        }
    }
    destroy_fixture(hwnd);
}

#[test]
#[ignore = "requires a private Windows desktop with disposable fixtures"]
fn desktop_glass_keeps_compatible_frames_during_drag_and_refresh() {
    use windows::Win32::UI::WindowsAndMessaging::{
        SetWindowPos, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER,
    };
    let _settings = crate::app::menu_tests::IsolatedSettings::new();
    let (mut app, [hwnd, other]) = desktop_list();
    app.privacy_mode = PrivacyMode::Glass;
    let viewport = Size::new(840., 600.);
    app.layout_viewport = viewport;
    let initial = app.capture_previews();
    finish(&mut app, initial);
    let original = app.previews.frames[&hwnd].list.clone();
    let sibling = app.previews.requests[&other].generation;
    let target = app.windows[0].target();
    PRINTS.set(0);
    let mut samples = Vec::new();
    let mut sample = |app: &App| {
        let shown = [ViewMode::List, ViewMode::Layout].map(|view| {
            matches!(
                Source::Glass.picture(app.previews.frames.get(&hwnd), view),
                Picture::Image(_)
            )
        });
        assert_eq!(shown, [true; 2]);
        samples.push(shown);
    };
    sample(&app);
    for i in 1..=8 {
        unsafe {
            SetWindowPos(
                HWND(hwnd as _),
                None,
                65 + 3 * i,
                65 + i,
                0,
                0,
                SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOSIZE,
            )
            .unwrap()
        };
        let work = if i == 8 {
            // A membership poll replaces the normal placement event for this step.
            app.update(Message::DesktopWindowListChanged)
        } else {
            app.update(Message::DesktopChanged {
                placements: vec![(target, win32::window_placement(hwnd))],
                reordered: i % 2 == 0,
            })
        };
        finish(&mut app, work);
        let work = app.capture_previews();
        finish(&mut app, work);
        sample(&app);
        assert_eq!(PRINTS.get(), 0);
    }
    let stable = app.update(Message::CheckPreviews(
        std::time::Instant::now() + std::time::Duration::from_millis(400),
    ));
    sample(&app);
    finish(&mut app, stable);
    sample(&app);
    assert_eq!(PRINTS.get(), 1);
    assert_ne!(app.previews.frames[&hwnd].list, original);
    let win = app.windows.iter().find(|win| win.hwnd == hwnd).unwrap();
    let card = crate::layout::layout_card_rect(win, &app.layout_geo().0);
    let x = (card.left + card.width() / 2) as f32;
    let y = (card.top + card.height() / 2) as f32;
    app.drag_start(hwnd, x, y, viewport);
    for i in 1..=8 {
        let work = app.drag_move_live(x + 6. * i as f32, y, viewport);
        finish(&mut app, work);
        let work = app.capture_previews();
        finish(&mut app, work);
        sample(&app);
        assert_eq!(PRINTS.get(), 1);
    }
    let end = app.update(Message::DragEnd);
    sample(&app);
    finish(&mut app, end);
    sample(&app);
    assert_eq!(PRINTS.get(), 2);
    assert_eq!(app.previews.requests[&other].generation, sibling);
    let work = app.update(Message::Refresh);
    app.windows.retain(|w| w.hwnd == hwnd || w.hwnd == other);
    app.previews.retain_windows(&app.windows);
    sample(&app);
    finish(&mut app, work);
    sample(&app);
    assert_eq!(PRINTS.get(), 4);
    let transitions = samples.windows(2).filter(|s| s[0] != s[1]).count();
    eprintln!(
        "samples={} transitions={transitions} external=1 internal=1 refresh=2",
        samples.len()
    );
    assert_eq!(transitions, 0);
    destroy_fixture(other);
    destroy_fixture(hwnd);
}

fn preview_width_of(handle: &iced::widget::image::Handle) -> u32 {
    match handle {
        iced::widget::image::Handle::Rgba { width, .. } => *width,
        _ => panic!("expected an RGBA preview"),
    }
}

#[test]
#[ignore = "requires a private Windows desktop with disposable fixtures"]
fn desktop_layout_toolbar_maximize_restore_refreshes_only_the_target() {
    use crate::app::commands::Command;
    use std::time::{Duration, Instant};

    let _settings = crate::app::menu_tests::IsolatedSettings::new();
    let (mut app, [target, other]) = desktop_list::<2>();
    app.view
        .group
        .update(toggle_group::Event::Toggle(ViewMode::Layout));
    app.layout_viewport = Size::new(840., 600.);
    app.display_scale = 1.0;
    app.selected = Some(target);
    let original = win32::window_placement(target).unwrap();
    let work = app.capture_previews();
    finish(&mut app, work);
    assert!(app.previews.frames[&target].captured);
    let old_width = preview_width_of(&app.previews.frames[&target].layout);
    let old_frame = app.previews.frames[&target].clone();
    let old_generation = app.previews.requests[&target].generation;
    let sibling = app.previews.requests[&other].generation;
    let target_info = app
        .windows
        .iter()
        .find(|win| win.hwnd == target)
        .unwrap()
        .target();
    PRINTS.set(0);

    let work = app.update(Message::Run(
        target_info,
        Command::Action(WindowAction::Maximize),
    ));
    finish(&mut app, work);
    assert_eq!(
        app.windows
            .iter()
            .find(|win| win.hwnd == target)
            .unwrap()
            .state,
        WindowState::Maximized
    );
    assert!(!app.previews.frames.contains_key(&target));
    assert_eq!(PRINTS.get(), 0, "printed during maximize animation");
    assert_eq!(app.previews.requests[&other].generation, sibling);
    let _ = app.update(Message::PreviewReady(
        target,
        old_generation,
        old_frame,
        None,
    ));
    assert!(!app.previews.frames.contains_key(&target));
    std::thread::sleep(Duration::from_millis(400));

    let work = app.update(Message::CheckPreviews(
        Instant::now() + Duration::from_secs(2),
    ));
    assert!(work.units() > 0);
    finish(&mut app, work);
    assert_eq!(
        PRINTS.get(),
        1,
        "only the target should capture after settle"
    );
    let frame = &app.previews.frames[&target];
    assert!(frame.captured);
    let maximized_width = preview_width_of(&frame.layout);
    assert_ne!(maximized_width, old_width);
    let maximized_rect = app
        .windows
        .iter()
        .find(|win| win.hwnd == target)
        .unwrap()
        .rect;
    assert!(maximized_rect.width() > original.rect.width());
    assert_eq!(app.previews.requests[&other].generation, sibling);

    PRINTS.set(0);
    let work = app.update(Message::Run(
        target_info,
        Command::Action(WindowAction::Restore),
    ));
    finish(&mut app, work);
    assert_eq!(
        app.windows
            .iter()
            .find(|win| win.hwnd == target)
            .unwrap()
            .state,
        WindowState::Normal
    );
    assert!(!app.previews.frames.contains_key(&target));
    assert_eq!(PRINTS.get(), 0, "printed during restore animation");
    std::thread::sleep(Duration::from_millis(400));
    let work = app.update(Message::CheckPreviews(
        Instant::now() + Duration::from_secs(2),
    ));
    assert!(work.units() > 0);
    finish(&mut app, work);
    assert_eq!(PRINTS.get(), 1);
    let frame = &app.previews.frames[&target];
    assert!(frame.captured);
    assert_ne!(preview_width_of(&frame.layout), maximized_width);
    assert_eq!(
        app.windows
            .iter()
            .find(|win| win.hwnd == target)
            .unwrap()
            .rect,
        original.rect
    );
    assert_eq!(app.previews.requests[&other].generation, sibling);

    PRINTS.set(0);
    let generation = app.previews.requests[&target].generation;
    let work = app.update(Message::Run(
        target_info,
        Command::Action(WindowAction::ToggleTopmost),
    ));
    finish(&mut app, work);
    assert_eq!(PRINTS.get(), 0);
    assert_eq!(app.previews.requests[&target].generation, generation);
    assert!(app.previews.frames[&target].captured);
    let work = app.update(Message::Run(
        target_info,
        Command::Action(WindowAction::ToggleTopmost),
    ));
    finish(&mut app, work);

    destroy_fixture(other);
    destroy_fixture(target);
}

#[test]
#[ignore = "requires a private Windows desktop with disposable fixtures"]
fn desktop_layout_toolbar_hidden_minimize_and_failed_capture_fallbacks() {
    use crate::app::commands::Command;
    use std::time::{Duration, Instant};
    use windows::Win32::UI::WindowsAndMessaging::{
        SetWindowDisplayAffinity, WDA_EXCLUDEFROMCAPTURE, WDA_NONE,
    };

    let _settings = crate::app::menu_tests::IsolatedSettings::new();
    let (mut app, [target]) = desktop_list();
    app.view
        .group
        .update(toggle_group::Event::Toggle(ViewMode::Layout));
    app.layout_viewport = Size::new(840., 600.);
    app.display_scale = 1.0;
    app.selected = Some(target);
    let target_info = app.windows[0].target();
    let work = app.capture_previews();
    finish(&mut app, work);
    assert!(app.previews.frames[&target].captured);

    app.privacy_mode = PrivacyMode::Hidden;
    let work = app.capture_previews();
    finish(&mut app, work);
    assert_eq!(app.previews.frames[&target].source, Source::Icon);
    PRINTS.set(0);
    let work = app.update(Message::Run(
        target_info,
        Command::Action(WindowAction::Maximize),
    ));
    finish(&mut app, work);
    assert_eq!(PRINTS.get(), 0);
    assert_eq!(app.previews.frames[&target].source, Source::Icon);
    assert_eq!(
        app.update(Message::CheckPreviews(
            Instant::now() + Duration::from_secs(2)
        ))
        .units(),
        0
    );

    app.privacy_mode = PrivacyMode::Normal;
    let work = app.update(Message::Run(
        target_info,
        Command::Action(WindowAction::Restore),
    ));
    finish(&mut app, work);
    let work = app.capture_previews();
    finish(&mut app, work);
    assert!(app.previews.frames[&target].captured);
    assert_eq!(app.previews.frames[&target].source, Source::Normal);

    PRINTS.set(0);
    let work = app.update(Message::Run(
        target_info,
        Command::Action(WindowAction::Minimize),
    ));
    finish(&mut app, work);
    assert!(!app.previews.frames[&target].captured);
    assert_eq!(app.previews.frames[&target].source, Source::Icon);
    assert_eq!(PRINTS.get(), 0);
    assert_eq!(app.previews.requests[&target].source, Source::Icon);
    let work = app.update(Message::CheckPreviews(
        Instant::now() + Duration::from_secs(2),
    ));
    finish(&mut app, work);
    assert_eq!(app.previews.requests[&target].source, Source::Icon);
    assert_eq!(PRINTS.get(), 0);

    let work = app.update(Message::Run(
        target_info,
        Command::Action(WindowAction::Restore),
    ));
    finish(&mut app, work);
    assert!(!app.previews.frames.contains_key(&target));
    assert_eq!(PRINTS.get(), 0);
    std::thread::sleep(Duration::from_millis(400));
    let work = app.update(Message::CheckPreviews(
        Instant::now() + Duration::from_secs(2),
    ));
    assert!(work.units() > 0);
    finish(&mut app, work);
    assert_eq!(PRINTS.get(), 1);
    assert!(app.previews.frames[&target].captured);
    assert_eq!(app.previews.frames[&target].source, Source::Normal);

    unsafe { SetWindowDisplayAffinity(HWND(target as _), WDA_EXCLUDEFROMCAPTURE).unwrap() };
    PRINTS.set(0);
    let work = app.update(Message::Run(
        target_info,
        Command::Action(WindowAction::Maximize),
    ));
    finish(&mut app, work);
    assert!(!app.previews.frames.contains_key(&target));
    std::thread::sleep(Duration::from_millis(400));
    let work = app.update(Message::CheckPreviews(
        Instant::now() + Duration::from_secs(2),
    ));
    assert!(work.units() > 0);
    finish(&mut app, work);
    assert_eq!(PRINTS.get(), 0);
    let frame = &app.previews.frames[&target];
    assert_eq!(frame.source, Source::Normal);
    assert!(!frame.captured);
    unsafe { SetWindowDisplayAffinity(HWND(target as _), WDA_NONE).unwrap() };
    destroy_fixture(target);
}
