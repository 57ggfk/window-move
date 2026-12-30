use super::*;
use crate::model::{WindowPlacement, WindowState};

fn screen(left: i32, top: i32, right: i32, bottom: i32, primary: bool) -> Screen {
    Screen {
        monitor: left as usize,
        rect: Rect {
            left,
            top,
            right,
            bottom,
        },
        primary,
        work_rect: None,
        dpi: 96,
    }
}

fn win(hwnd: usize, title: &str, screen: usize, left: i32, top: i32, w: i32, h: i32) -> WindowInfo {
    WindowInfo {
        hwnd,
        pid: 1,
        title: title.into(),
        program: "app.exe".into(),
        screen,
        rect: Rect {
            left,
            top,
            right: left + w,
            bottom: top + h,
        },
        state: WindowState::Normal,
        topmost: false,
    }
}

#[test]
fn invalid_minimized_coordinates_fall_back_to_primary_and_disconnected_layout_is_empty() {
    let screens = [
        screen(-32800, -32800, -31000, -31000, false),
        screen(0, 0, 800, 500, true),
    ];
    let placement = WindowPlacement {
        rect: Rect {
            left: -32000,
            top: -32000,
            right: -31840,
            bottom: -31972,
        },
        monitor: 123,
        state: WindowState::Minimized,
        topmost: false,
    };
    assert_eq!(placement.screen_index(&screens), 1);
    assert_eq!(placement.screen_index(&screens[..1]), 0);
    let mut win = win(42, "Fixture", 1, 0, 0, 800, 500);
    win.state = WindowState::Minimized;
    let (geo, scroll, _) = scrolled_layout(
        &[],
        std::slice::from_ref(&win),
        LayoutDirection::Auto,
        77,
        400.,
        500.,
    );
    assert!(geo.strips(&[win], &Default::default(), true).is_empty());
    assert_eq!(scroll, 0);
}

#[test]
fn minimized_items_are_never_cards_even_when_selected_or_filling_the_screen() {
    let screens = [screen(-900, 0, 0, 600, true)];
    let mut item = win(12, "Editor", 0, -900, 0, 900, 600);
    item.state = WindowState::Minimized;
    let windows = [item];
    let geo = scrolled_layout(&screens, &windows, LayoutDirection::Auto, 0, 640., 480.).0;
    assert!(layout_draw_order(&windows, "Editor", Some(12)).is_empty());
    assert_eq!(hit_test(&geo, windows.iter(), 80., 80.), None);
}

#[test]
fn strip_geometry_keeps_empty_targets_stable_and_converts_negative_drops() {
    let screens = [
        screen(0, 0, 1200, 800, true),
        screen(-1200, -100, 0, 700, false),
    ];
    let mut item = win(7, "Editor", 0, 100, 100, 500, 400);
    item.state = WindowState::Minimized;
    let windows = [item];
    let (geo, _, _) = scrolled_layout(&screens, &windows, LayoutDirection::Auto, 0, 1240., 600.);
    let rows = geo.strips(&windows, &Default::default(), false);
    assert_eq!(rows.len(), 1);
    let targets = geo.strips(&windows, &Default::default(), true);
    assert_eq!(rows[0].bounds, targets[0].bounds);
    assert_eq!(targets[1].bounds.bottom, geo.screen_rects[1].bottom);
    let drop = |x, y| geo.minimized_drop(&targets, 0, x, y);
    assert_eq!(
        drop(40., 50.),
        Some(strip::DropTarget {
            screen: 1,
            point: Some((-1160, -40))
        })
    );
    assert_eq!(
        drop(40., 410.),
        Some(strip::DropTarget {
            screen: 1,
            point: None
        })
    );
    assert!(drop(800., rows[0].bounds.top as f32 + 5.).is_none());
    assert!(drop(2., 50.).is_none());
    assert_eq!(
        WindowPlacement {
            rect: screens[1].rect,
            monitor: 123,
            state: WindowState::Minimized,
            topmost: false
        }
        .screen_index(&screens),
        1
    );
}

#[test]
fn portrait_reserves_occupied_rows_only_and_clamps_scroll_after_collapse() {
    let screens = [
        screen(0, 0, 800, 500, true),
        screen(800, 0, 1600, 500, false),
    ];
    let mut windows = Vec::new();
    for hwnd in 0..10 {
        let mut item = win(hwnd, "Editor", 0, 10, 10, 100, 100);
        item.state = WindowState::Minimized;
        windows.push(item);
    }
    let layout = |items: &[WindowInfo], scroll| {
        scrolled_layout(
            &screens,
            items,
            LayoutDirection::Portrait,
            scroll,
            236.,
            180.,
        )
    };
    let (geo, _, limit) = layout(&windows, 0);
    let offsets = [(0, 50)].into_iter().collect();
    let rows = geo.strips(&windows, &offsets, false);
    let row = &rows[0];
    assert!(row.bounds.bottom <= geo.screen_rects[1].top);
    assert_eq!(row.visible(), &[9]);
    assert_eq!(row.overflow, 9);
    assert_eq!(
        row.hit(row.bounds.left + strip::LABEL, row.bounds.top + 5),
        Some(9)
    );
    assert_eq!(
        row.hit(row.bounds.left + strip::LABEL - 1, row.bounds.top + 5),
        None
    );
    assert_eq!(row.hit(row.bounds.right - 1, row.bounds.top + 5), None);
    let (collapsed, scroll, max) = layout(&[], limit);
    assert_eq!(scroll, max);
    assert!(max < limit);
    assert_eq!(
        collapsed.screen_rects[0].bottom,
        collapsed.screen_rects[1].top
    );
    assert!(collapsed.strips(&[], &offsets, false).is_empty());
}

#[test]
fn portrait_stacks_screens_and_scales_to_width() {
    let screens = vec![
        screen(-1000, 0, 0, 500, true),
        screen(0, -200, 500, 800, false),
    ];
    let geo = layout_geometry(
        &screens,
        Rect {
            left: 0,
            top: 0,
            right: 760,
            bottom: 700,
        },
        LayoutDirection::Portrait,
        360,
        80,
    )
    .unwrap();
    assert_eq!(geo.axis, LayoutAxis::Portrait);
    assert_eq!(geo.screen_rects[0].left, 20);
    assert_eq!(geo.screen_rects[0].right, 380);
    assert_eq!(geo.screen_rects[0].top, 100);
    assert_eq!(geo.screen_rects[0].bottom, 280);
    assert!((geo.scales[0] - 0.36).abs() < 1e-5);
    assert!((geo.scales[1] - 0.72).abs() < 1e-5);
    assert_eq!(
        canvas_to_screen_with_origin(&geo, 200.0, 640.0),
        Some((1, 250, 300))
    );
}

#[test]
fn auto_picks_portrait_when_narrow_or_tall() {
    let screens = vec![screen(0, 0, 1920, 1080, true)];
    assert_eq!(
        layout_geometry(
            &screens,
            Rect {
                left: 0,
                top: 0,
                right: 760,
                bottom: 700
            },
            LayoutDirection::Auto,
            360,
            80
        )
        .unwrap()
        .axis,
        LayoutAxis::Portrait
    );
    assert_eq!(
        layout_geometry(
            &screens,
            Rect {
                left: 0,
                top: 0,
                right: 1100,
                bottom: 700
            },
            LayoutDirection::Auto,
            360,
            80
        )
        .unwrap()
        .axis,
        LayoutAxis::Horizontal
    );
}

#[test]
fn query_matches_program_title_handle_and_screen() {
    let mut w = win(0xabc123, "Quarterly Planning", 1, 10, 20, 400, 300);
    w.program = "planner.exe".into();
    for q in [
        "planner",
        "QUARTERLY",
        "abc123",
        "0xabc",
        "屏幕 2",
        "screen 2",
    ] {
        assert!(window_matches_query(&w, q), "query {q} should match");
    }
    assert!(!window_matches_query(&w, "screen 1"));
    assert!(window_matches_query(&w, " "));
}

#[test]
fn layout_orders_matches_last_and_dims_unmatched() {
    let windows = vec![
        win(1, "background", 0, 0, 0, 100, 80),
        win(2, "needle", 0, 0, 0, 100, 80),
    ];
    let ordered = layout_draw_order(&windows, "needle", None);
    assert_eq!(ordered.len(), 2);
    assert_eq!(ordered.last().unwrap().hwnd, 2);
    assert_eq!(layout_dim_alpha(ordered[0], "needle"), 72);
    assert_eq!(layout_dim_alpha(ordered[1], "needle"), 255);
}

#[test]
fn layout_card_rect_offsets_by_real_screen_and_scales() {
    // Screen 2 sits to the right at x=1920; window inside it at (2000, 100).
    let screens = vec![
        screen(0, 0, 1920, 1080, true),
        screen(1920, 0, 3840, 1080, false),
    ];
    let geo = layout_geometry(
        &screens,
        Rect {
            left: 0,
            top: 0,
            right: 1080,
            bottom: 700,
        },
        LayoutDirection::Auto,
        0,
        40,
    )
    .unwrap();
    let w = win(0xabc, "Second screen window", 1, 2000, 100, 400, 300);
    let card = layout_card_rect(&w, &geo);
    // The window is 400px wide on a 1920px screen, so half the screen width.
    assert!(
        card.width() > card.height(),
        "card keeps window aspect ratio"
    );
    // The card must be inside screen 2's canvas rect (right half).
    let screen2 = geo.screen_rects[1];
    assert!(card.left >= screen2.left && card.left < screen2.right);
}

#[test]
fn hit_order_prefers_selection_and_excludes_right_and_bottom_edges() {
    let screens = [screen(0, 0, 500, 300, true)];
    let windows = [
        win(1, "selected", 0, 10, 10, 100, 80),
        win(2, "match", 0, 10, 10, 100, 80),
    ];
    let (geometry, _, _) =
        scrolled_layout(&screens, &windows, LayoutDirection::Auto, 0, 540.0, 340.0);
    let hit = |selected, left, top| {
        let ordered = layout_draw_order(&windows, "match", selected);
        hit_test(&geometry, ordered.into_iter(), left, top)
    };
    assert_eq!(hit(None, 30.0, 30.0), Some(2));
    assert_eq!(hit(Some(1), 129.5, 109.5), Some(1));
    assert_eq!(hit(Some(1), 130.0, 50.0), None);
    assert_eq!(hit(Some(1), 50.0, 110.0), None);
}

#[test]
fn scrolling_clamps_before_projecting_to_negative_screen_coordinates() {
    let screens = [screen(-500, -200, 0, 300, true)];
    let project = |scroll| {
        scrolled_layout(
            &screens,
            &[],
            LayoutDirection::Portrait,
            scroll,
            540.0,
            320.0,
        )
    };
    let (top, scroll, limit) = project(-20);
    assert_eq!((scroll, limit), (0, 200));
    assert_eq!(top.screen_point(0, 20.0, 20.0), (-500, -200));
    let (bottom, scroll, _) = project(800);
    assert_eq!(scroll, limit);
    assert_eq!(bottom.screen_point(0, 20.0, 20.0), (-500, 0));
}

#[test]
fn scrollbar_geometry_clamps_thumb_to_track_at_first_middle_and_last() {
    assert!(layout_scrollbar(800., 600., 0, 0).is_none());
    assert!(layout_scrollbar(0., 600., 0, 100).is_none());
    let first = layout_scrollbar(800., 600., -50, 600).unwrap();
    let middle = layout_scrollbar(800., 600., 300, 600).unwrap();
    let last = layout_scrollbar(800., 600., 999, 600).unwrap();
    assert_eq!(
        first.track,
        Rectangle::new(Point::new(790.0, 0.0), Size::new(10.0, 600.0))
    );
    assert_eq!(first.thumb.width, SCROLLBAR_WIDTH);
    assert_eq!(first.thumb.height, 300.0);
    assert_eq!(first.thumb.y, 0.0);
    assert_eq!(middle.thumb.y, 150.0);
    assert_eq!(last.thumb.y, 300.0);
    for bar in [first, middle, last] {
        assert!(bar.thumb.y >= bar.track.y);
        assert!(bar.thumb.y + bar.thumb.height <= bar.track.y + bar.track.height);
        assert_eq!(bar.max_scroll, 600);
    }
}

#[test]
fn scrollbar_minimum_thumb_stays_inside_short_tracks() {
    let tall = layout_scrollbar(800., 600., 0, 60_000).unwrap();
    assert_eq!(tall.thumb.height, SCROLLBAR_MIN_THUMB);
    let mid = layout_scrollbar(800., 600., 30_000, 60_000).unwrap();
    assert_eq!(mid.thumb.y, (600.0 - SCROLLBAR_MIN_THUMB) * 0.5);
    assert!(mid.thumb.y + mid.thumb.height <= mid.track.height);

    let short = layout_scrollbar(40., 20., 0, 100).unwrap();
    assert_eq!(short.thumb.height, 20.0);
    assert_eq!(short.thumb.y, 0.0);
    assert_eq!(short.scroll_offset(5.0, 0.5, 7), 7);
    assert_eq!(short.scroll_offset(5.0, 0.5, 999), 100);
}

#[test]
fn scrollbar_grab_and_offsets_cover_positions_and_out_of_canvas_drag() {
    let bar = layout_scrollbar(800., 600., 0, 6000).unwrap();
    let thumb_quarter = Point::new(bar.thumb.x + 2.0, bar.thumb.y + bar.thumb.height * 0.25);
    assert!((bar.grab_at(thumb_quarter) - 0.25).abs() < 1e-6);
    let empty = Point::new(bar.thumb.x + 2.0, bar.track.y + bar.track.height - 1.0);
    assert_eq!(bar.grab_at(empty), 0.5);
    assert!(bar.hit(Point::new(790.0, 300.0)));
    assert!(!bar.hit(Point::new(789.9, 300.0)));
    assert!(!bar.hit(Point::new(800.0, 300.0)));

    let top = bar.thumb.height * 0.5;
    let middle = bar.track.height * 0.5;
    let bottom = bar.track.height - bar.thumb.height * 0.5;
    assert_eq!(bar.scroll_offset(top, 0.5, 0), 0);
    assert_eq!(bar.scroll_offset(middle, 0.5, 0), 3000);
    assert_eq!(bar.scroll_offset(bottom, 0.5, 0), 6000);
    assert_eq!(bar.scroll_offset(-200.0, 0.5, 0), 0);
    assert_eq!(bar.scroll_offset(bar.track.height + 2000.0, 0.5, 0), 6000);
    let quarter_pointer = bar.thumb.height * 0.25 + (bar.track.height - bar.thumb.height) * 0.5;
    assert_eq!(bar.scroll_offset(quarter_pointer, 0.25, 0), 3000);
}

#[test]
fn scrollbar_disappears_when_collapsed_strips_remove_overflow() {
    let screens = [
        screen(0, 0, 800, 500, true),
        screen(800, 0, 1600, 500, false),
    ];
    let minimized: Vec<_> = (0..2)
        .map(|hwnd| {
            let mut item = win(hwnd, "Editor", hwnd, 10, 10, 100, 100);
            item.state = WindowState::Minimized;
            item
        })
        .collect();
    let (_, _, max_before) = scrolled_layout(
        &screens,
        &minimized,
        LayoutDirection::Portrait,
        0,
        236.,
        280.,
    );
    assert!(max_before > 0);
    let bar = layout_scrollbar(236., 280., 0, max_before).unwrap();
    assert!(bar.thumb.height >= SCROLLBAR_MIN_THUMB.min(bar.track.height));
    assert!(bar.thumb.y + bar.thumb.height <= bar.track.height);

    let (_, clamped, max_after) = scrolled_layout(
        &screens,
        &[],
        LayoutDirection::Portrait,
        max_before,
        236.,
        280.,
    );
    assert_eq!(max_after, 0);
    assert_eq!(clamped, 0);
    assert!(layout_scrollbar(236., 280., clamped, max_after).is_none());
}
