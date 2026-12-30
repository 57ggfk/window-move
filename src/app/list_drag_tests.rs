use super::list_drag::{self, Panel};
use super::*;
use crate::i18n::{self, Language};
use crate::model::{Rect, Screen, WindowInfo, WindowState};
use iced::{Point, Rectangle, Size};

fn screen(
    monitor: usize,
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
    dpi: u32,
    primary: bool,
) -> Screen {
    Screen {
        monitor,
        rect: Rect {
            left,
            top,
            right,
            bottom,
        },
        work_rect: Some(Rect {
            left,
            top,
            right,
            bottom: bottom - 40,
        }),
        primary,
        dpi,
    }
}

#[test]
fn layouts_cover_two_to_six_screens_with_physical_order() {
    let cases: &[(Vec<Screen>, Vec<Vec<usize>>)] = &[
        (
            vec![
                screen(1, 0, 0, 1920, 1080, 96, true),
                screen(2, 1920, 0, 3840, 1080, 96, false),
            ],
            vec![vec![0, 1]],
        ),
        (
            vec![
                screen(1, 0, 0, 1920, 1080, 96, true),
                screen(2, 0, 1080, 1920, 2160, 96, false),
            ],
            vec![vec![0], vec![1]],
        ),
        (
            vec![
                screen(1, 0, 0, 1920, 1080, 96, true),
                screen(2, 1920, 0, 3840, 1080, 96, false),
                screen(3, 3840, 0, 5760, 1080, 96, false),
            ],
            vec![vec![0, 1, 2]],
        ),
        (
            vec![
                screen(1, 0, 0, 1920, 1080, 96, true),
                screen(2, 1920, 0, 3840, 1080, 96, false),
                screen(3, 0, 1080, 1920, 2160, 96, false),
                screen(4, 1920, 1080, 3840, 2160, 96, false),
            ],
            vec![vec![0, 1], vec![2, 3]],
        ),
    ];
    let area = Rectangle::new(Point::ORIGIN, Size::new(844.0, 696.0));
    for (screens, expected) in cases {
        let panel = list_drag::layout(area, screens);
        let rows = list_drag::screen_rows(screens, area.width);
        assert_eq!(rows, *expected, "{} screens", screens.len());
        assert_eq!(panel.cards.len(), screens.len());
        for card in &panel.cards {
            assert!(area.contains(Point::new(card.rect.x, card.rect.y)));
            assert!(card.rect.x + card.rect.width <= area.x + area.width + 0.01);
            assert!(card.rect.y + card.rect.height <= area.y + area.height + 0.01);
            assert!(card.rect.width >= 140.0 && card.rect.width <= 300.0);
        }
    }
}

#[test]
fn five_six_and_many_screens_wrap_and_center_last_row() {
    let mut screens = Vec::new();
    for index in 0..8 {
        let x = ((index % 4) * 1920) as i32;
        let y = ((index / 4) * 1080) as i32;
        screens.push(screen(index + 1, x, y, x + 1920, y + 1080, 96, index == 0));
    }
    let area = Rectangle::new(Point::ORIGIN, Size::new(844.0, 696.0));
    for count in [5, 6, 8] {
        let panel = list_drag::layout(area, &screens[..count]);
        assert_eq!(panel.cards.len(), count);
        let last_row_x = panel
            .cards
            .iter()
            .filter(|card| card.rect.y == panel.cards.last().unwrap().rect.y)
            .map(|card| card.rect.x)
            .reduce(f32::min)
            .unwrap();
        let last_row_right = panel
            .cards
            .iter()
            .filter(|card| card.rect.y == panel.cards.last().unwrap().rect.y)
            .map(|card| card.rect.x + card.rect.width)
            .reduce(f32::max)
            .unwrap();
        let left_margin = last_row_x - area.x;
        let right_margin = area.x + area.width - last_row_right;
        assert!(
            (left_margin - right_margin).abs() < 1.0,
            "last row centered for {count}"
        );
    }
}

#[test]
fn narrow_area_keeps_all_cards_reachable() {
    let screens = (0..6)
        .map(|index| {
            screen(
                index + 1,
                index as i32 * 1920,
                0,
                (index + 1) as i32 * 1920,
                1080,
                96,
                index == 0,
            )
        })
        .collect::<Vec<_>>();
    let area = Rectangle::new(Point::ORIGIN, Size::new(244.0, 320.0));
    let panel = list_drag::layout(area, &screens);
    assert_eq!(panel.cards.len(), 6);
    for card in &panel.cards {
        assert!(
            card.rect.width >= 140.0 && card.rect.x + card.rect.width <= area.x + area.width + 0.01
        );
        assert!(card.rect.y + card.rect.height <= area.y + area.height + 0.01);
    }
}

#[test]
fn hit_test_distinguishes_cards_gaps_and_outside() {
    let screens = vec![
        screen(1, 0, 0, 1920, 1080, 96, true),
        screen(2, 1920, 0, 3840, 1080, 144, false),
    ];
    let area = Rectangle::new(Point::ORIGIN, Size::new(844.0, 696.0));
    let panel = list_drag::layout(area, &screens);
    for card in &panel.cards {
        assert_eq!(
            list_drag::hit_screen(&panel, card.rect.center()),
            Some(card.screen)
        );
    }
    assert_eq!(
        list_drag::hit_screen(&panel, Point::new(area.x + 1.0, area.y + 1.0)),
        None
    );
    assert_eq!(
        list_drag::hit_screen(&panel, Point::new(area.x - 10.0, area.y + 100.0)),
        None
    );
    let gap_x = panel.cards[0].rect.x + panel.cards[0].rect.width + 1.0;
    assert_eq!(
        list_drag::hit_screen(&panel, Point::new(gap_x, panel.cards[0].rect.y + 20.0)),
        None
    );
}

#[test]
fn source_and_drop_footprints_match_centered_win32_formula() {
    let screen_zero = screen(1, -1920, 0, 0, 1080, 144, true);
    let screen_one = screen(2, 0, 0, 1920, 1080, 96, false);
    let screens = vec![screen_zero.clone(), screen_one.clone()];
    let area = Rectangle::new(Point::ORIGIN, Size::new(844.0, 696.0));
    let panel = list_drag::layout(area, &screens);
    let window_rect = Rect {
        left: -1500,
        top: 120,
        right: -700,
        bottom: 520,
    };
    let source = &panel.cards[0];
    let footprint =
        list_drag::source_footprint(source.display, screen_zero.work_rect.unwrap(), window_rect)
            .unwrap();
    assert!(footprint.x >= source.display.x && footprint.y >= source.display.y);
    assert!(footprint.width > 0.0 && footprint.height > 0.0);
    let expected_x = source.display.x
        + (window_rect.left - screen_zero.work_rect.unwrap().left) as f32
            / screen_zero.work_rect.unwrap().width() as f32
            * source.display.width;
    assert!((footprint.x - expected_x).abs() < 0.01);

    let target = &panel.cards[1];
    let predicted = list_drag::drop_footprint(
        target.display,
        screen_one.work_rect.unwrap(),
        &screen_one,
        window_rect,
    );
    let width = window_rect.width();
    let height = window_rect.height();
    let actual_left = screen_one.rect.left + (screen_one.rect.width() - width) / 2;
    let _actual_top = screen_one.rect.top + (screen_one.rect.height() - height) / 2;
    assert_eq!(actual_left, (1920 - width) / 2);
    let expected_left = target.display.x
        + (actual_left - screen_one.work_rect.unwrap().left) as f32
            / screen_one.work_rect.unwrap().width() as f32
            * target.display.width;
    assert!((predicted.x - expected_left).abs() < 0.01);
    assert!(predicted.width > 0.0 && predicted.height > 0.0);
}

#[test]
fn single_screen_produces_no_panel_and_three_languages_exist() {
    let area = Rectangle::new(Point::ORIGIN, Size::new(844.0, 696.0));
    let screens = vec![screen(1, 0, 0, 1920, 1080, 96, true)];
    assert!(list_drag::layout(area, &screens).cards.is_empty());
    for key in [
        "drag_current_screen",
        "drag_selected_count",
        "drag_drop_hint",
    ] {
        let zh_cn = i18n::tr(Language::ZhCn, key);
        let zh_tw = i18n::tr(Language::ZhTw, key);
        let en = i18n::tr(Language::En, key);
        assert!(!zh_cn.is_empty() && !zh_tw.is_empty() && !en.is_empty());
        assert_ne!(zh_cn, en);
        assert_ne!(zh_tw, en);
    }
}

#[test]
fn panel_only_appears_after_threshold_and_stays_stable() {
    let mut app = App {
        screens: vec![
            screen(1, 0, 0, 1920, 1080, 96, true),
            screen(2, 1920, 0, 3840, 1080, 96, false),
        ],
        list_bounds: Rectangle::with_size(Size::new(1080., 760.)),
        windows: vec![WindowInfo {
            hwnd: 7,
            pid: 1,
            title: "Fixture".into(),
            program: "fixture.exe".into(),
            screen: 0,
            rect: Rect {
                left: 100,
                top: 100,
                right: 500,
                bottom: 300,
            },
            state: WindowState::Normal,
            topmost: false,
        }],
        ..App::default()
    };
    let _ = app.update(Message::ListDragStart(7, 100.0, 40.0));
    assert!(app.drag.is_some());
    let _ = app.update(Message::ListDragMove(160.0, 120.0));
    let panel: Panel = app.list_drag_panel.clone().unwrap();
    let _ = app.update(Message::ListDragMove(300.0, 220.0));
    assert_eq!(app.list_drag_panel.as_ref(), Some(&panel));
    let target_card = panel.cards.iter().find(|card| card.screen == 1).unwrap();
    let _ = app.update(Message::ListDragMove(
        target_card.rect.center().x,
        target_card.rect.center().y,
    ));
    assert_eq!(app.drag.as_ref().unwrap().list_hover, Some(1));
    let _ = app.update(Message::ListDragEnd);
    assert!(app.list_drag_panel.is_none());
    assert!(app.drag.is_none());
}
