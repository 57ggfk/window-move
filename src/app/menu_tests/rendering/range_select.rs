use super::*;

fn range_window(hwnd: usize, screen: usize, title: &str) -> WindowInfo {
    WindowInfo {
        hwnd,
        pid: 1,
        title: title.into(),
        program: "fixture.exe".into(),
        screen,
        rect: Rect {
            left: screen as i32 * 1920 + 120,
            top: 80,
            right: screen as i32 * 1920 + 920,
            bottom: 620,
        },
        state: WindowState::Normal,
        topmost: false,
    }
}

fn range_screenshot_app(language: Language, dark: bool, size: Size) -> App {
    let screens = (0..3_usize)
        .map(|index| Screen {
            monitor: index + 1,
            rect: Rect {
                left: index as i32 * 1920,
                top: 0,
                right: (index as i32 + 1) * 1920,
                bottom: 1080,
            },
            primary: index == 0,
            work_rect: None,
            dpi: 96,
        })
        .collect();
    let windows = [
        (11, 0, "Alpha — 文档"),
        (22, 0, "Bravo — 终端"),
        (33, 1, "Charlie — 浏览器"),
        (44, 1, "Delta — 编辑器"),
        (55, 2, "Echo — 音乐"),
        (66, 2, "Foxtrot — 设置"),
    ]
    .into_iter()
    .map(|(hwnd, screen, title)| range_window(hwnd, screen, title))
    .collect();
    App {
        screens,
        windows,
        language,
        system_dark: dark,
        layout_viewport: size,
        ..App::default()
    }
}

#[test]
#[ignore = "renders synthetic Shift range selection screenshots with tiny-skia"]
fn shift_range_selection_screenshot_matrix() {
    let regular = Size::new(1080., 760.);
    let narrow = Size::new(480., 420.);
    let cases: Vec<(&str, Language, bool, Size)> = vec![
        ("shift-range-zhcn-light", Language::ZhCn, false, regular),
        ("shift-range-en-dark", Language::En, true, regular),
        ("shift-range-zhtw-narrow", Language::ZhTw, false, narrow),
    ];
    for (name, language, dark, size) in cases {
        let mut app = range_screenshot_app(language, dark, size);
        let _ = app.select_with_modifiers(11, false, false);
        let before = draw(&app, size, 1., &format!("{name}-before"));
        let _ = app.select_with_modifiers(44, true, false);
        let after = draw(&app, size, 1., &format!("{name}-after"));
        assert_ne!(before, after, "{name}");
        assert_eq!(app.selected_handles(), vec![11, 22, 33, 44]);

        let mut app = range_screenshot_app(language, dark, size);
        let _ = app.update(Message::Query("a".into()));
        let _ = app.select_with_modifiers(11, false, true);
        let _ = app.select_with_modifiers(44, false, true);
        let before = draw(&app, size, 1., &format!("{name}-additive-before"));
        let _ = app.select_with_modifiers(33, true, true);
        let after = draw(&app, size, 1., &format!("{name}-additive-after"));
        assert_ne!(before, after, "{name} additive");
        assert_eq!(app.selected_handles(), vec![11, 33, 44]);
    }
}
