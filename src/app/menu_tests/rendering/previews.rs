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
        "preview_hidden",
        "preview_unavailable",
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
