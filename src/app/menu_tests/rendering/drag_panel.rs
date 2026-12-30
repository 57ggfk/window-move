use super::*;
use crate::app::list_drag;
use crate::i18n::Language;

fn fixtures(screens: Vec<Screen>) -> App {
    let mut app = sample();
    app.screens = screens;
    app.windows.clear();
    for (index, screen) in app.screens.iter().enumerate() {
        let origin = screen.rect;
        app.windows.push(WindowInfo {
            hwnd: 100 + index,
            pid: 1,
            title: format!("Fixture {index}"),
            program: "fixture.exe".into(),
            screen: index,
            rect: Rect {
                left: origin.left + 80,
                top: origin.top + 60,
                right: origin.left + 620,
                bottom: origin.top + 420,
            },
            state: WindowState::Normal,
            topmost: false,
        });
    }
    app.selected = Some(100);
    app.language = Language::ZhCn;
    app
}

fn screen(index: usize, rect: Rect, dpi: u32, primary: bool) -> Screen {
    Screen {
        monitor: index + 1,
        work_rect: Some(Rect {
            left: rect.left,
            top: rect.top,
            right: rect.right,
            bottom: rect.bottom - 40,
        }),
        rect,
        primary,
        dpi,
    }
}

fn rect(left: i32, top: i32, width: i32, height: i32) -> Rect {
    Rect {
        left,
        top,
        right: left + width,
        bottom: top + height,
    }
}

fn panel_shot(app: &mut App, size: Size, scale: f32, name: &str, hover: usize) {
    let pixels = Size::new((size.width * scale) as u32, (size.height * scale) as u32);
    let before_name = format!("{name}-before");
    let after_name = format!("{name}-after");
    if std::env::var_os("WM_UI_SHOTS").is_some() {
        draw(
            app,
            size,
            scale,
            &format!(
                "{before_name}-{width}x{height}",
                width = pixels.width,
                height = pixels.height
            ),
        );
    }
    let _ = app.update(Message::ListDragStart(100, 120., 120.));
    let _ = app.update(Message::ListDragMove(126., 124.));
    let panel = app.list_drag_panel.clone().expect("screen picker panel");
    for (i, card) in panel.cards.iter().enumerate() {
        for (outer, inner) in [(panel.area, card.rect), (card.rect, card.display)] {
            assert!(outer.contains(inner.position()));
            assert!(inner.x + inner.width <= outer.x + outer.width);
            assert!(inner.y + inner.height <= outer.y + outer.height);
        }
        assert!(panel.cards[..i]
            .iter()
            .all(|other| other.rect.intersection(&card.rect).is_none()));
        let point = card.rect.center();
        let _ = app.update(Message::ListDragMove(point.x, point.y));
        assert_eq!(app.drag.as_ref().unwrap().list_hover, Some(card.screen));
        let mut renderer = iced::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.));
        let mut ui = UserInterface::build(app.view(), size, Cache::default(), &mut renderer);
        let mut messages = Vec::new();
        let _ = ui.update(
            &[iced::Event::Mouse(mouse::Event::ButtonReleased(
                Button::Left,
            ))],
            mouse::Cursor::Available(point),
            &mut renderer,
            &mut clipboard::Null,
            &mut messages,
        );
        let expected = app.screens[card.screen].target();
        assert!(
            messages.iter().any(
                |message| matches!(message, Message::ListDropTarget(target) if *target == expected)
            ),
            "{name} {card:?} {messages:?}"
        );
    }
    let point = panel.cards[hover].rect.center();
    let _ = app.update(Message::ListDragMove(point.x, point.y));
    assert_eq!(app.drag.as_ref().unwrap().list_hover, Some(hover));
    draw(
        app,
        size,
        scale,
        &format!(
            "{after_name}-{width}x{height}",
            width = pixels.width,
            height = pixels.height
        ),
    );
    let _ = app.update(Message::ListDragEnd);
}

#[test]
#[ignore = "renders the synthetic list drag screenshot matrix with tiny-skia"]
fn list_drag_panel_screenshot_matrix() {
    let original = Size::new(2240., 1400.);
    let standard = Size::new(1920., 1080.);
    let narrow = Size::new(480., 420.);
    let cases: Vec<(&str, Size, f32, Language, bool, Vec<Screen>, usize)> = vec![
        (
            "original-2240x1400-125-2screen-zhcn-light",
            original,
            1.25,
            Language::ZhCn,
            false,
            vec![
                screen(0, rect(0, 0, 2240, 1400), 120, true),
                screen(1, rect(2240, 0, 1920, 1080), 96, false),
            ],
            1,
        ),
        (
            "standard-1920x1080-100-3screen-zhtw-dark",
            standard,
            1.0,
            Language::ZhTw,
            true,
            vec![
                screen(0, rect(-1920, 0, 1920, 1080), 144, false),
                screen(1, rect(0, 0, 1920, 1080), 96, true),
                screen(2, rect(1920, 0, 1920, 1080), 96, false),
            ],
            2,
        ),
        (
            "standard-1920x1080-100-4screen-en-light",
            standard,
            1.0,
            Language::En,
            false,
            vec![
                screen(0, rect(-1920, 0, 1920, 1080), 96, false),
                screen(1, rect(0, 0, 1920, 1080), 120, true),
                screen(2, rect(-1920, 1080, 1920, 1080), 96, false),
                screen(3, rect(0, 1080, 1920, 1080), 96, false),
            ],
            3,
        ),
        (
            "standard-1920x1080-100-5screen-zhcn-dark",
            standard,
            1.0,
            Language::ZhCn,
            true,
            (0..5_i32)
                .map(|index| {
                    screen(
                        index as usize,
                        rect((index % 3) * 1920, (index / 3) * 1080, 1920, 1080),
                        96,
                        index == 1_i32,
                    )
                })
                .collect(),
            4,
        ),
        (
            "standard-1920x1080-100-6screen-zhtw-light",
            standard,
            1.0,
            Language::ZhTw,
            false,
            (0..6_i32)
                .map(|index| {
                    screen(
                        index as usize,
                        rect((index % 3) * 1920, (index / 3) * 1080, 1920, 1080),
                        96,
                        index == 0_i32,
                    )
                })
                .collect(),
            5,
        ),
        (
            "narrow-480x420-8screen-en-dark",
            narrow,
            1.0,
            Language::En,
            true,
            (0..8_i32)
                .map(|index| {
                    screen(
                        index as usize,
                        rect((index % 4) * 1280, (index / 4) * 720, 1280, 720),
                        96,
                        index == 2_i32,
                    )
                })
                .collect(),
            7,
        ),
    ];
    for (name, size, scale, language, dark, screens, hover) in cases {
        let mut app = fixtures(screens);
        app.language = language;
        app.view = ViewSelector::new(language, app.view.mode(), app.view.theme());
        app.system_dark = dark;
        let mut bounds = crate::app::input::ListBounds::default();
        let mut renderer = iced::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.));
        UserInterface::build(app.view(), size, Cache::default(), &mut renderer)
            .operate(&renderer, &mut bounds);
        app.list_bounds = bounds.0;
        assert!(app.list_drag_panel.is_none());
        assert_eq!(
            list_drag::layout(app.list_bounds, &app.screens).cards.len(),
            hover + 1
        );
        panel_shot(&mut app, size, scale, name, hover);
        if app.screens.len() == 8 {
            let small = Size::new(480., 320.);
            UserInterface::build(app.view(), small, Cache::default(), &mut renderer)
                .operate(&renderer, &mut bounds);
            app.list_bounds = bounds.0;
            panel_shot(&mut app, small, scale, "small-8screen-en-dark", hover);
        }
    }
}

#[test]
fn single_screen_and_empty_target_have_no_panel() {
    let mut app = fixtures(vec![screen(0, rect(0, 0, 1920, 1080), 96, true)]);
    app.layout_viewport = Size::new(1080., 760.);
    let work = app.update(Message::ListDragStart(100, 120., 120.));
    assert!(app.list_drag_panel.is_none());
    let _ = app.update(Message::ListDragMove(126., 124.));
    assert!(app.list_drag_panel.is_none());
    let _ = work;
}
