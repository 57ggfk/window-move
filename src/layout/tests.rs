use super::*;
use crate::model::WindowState;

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
    let (geometry, _, _) = scrolled_layout(&screens, LayoutDirection::Auto, 0, 540.0, 340.0);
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
    let project =
        |scroll| scrolled_layout(&screens, LayoutDirection::Portrait, scroll, 540.0, 320.0);
    let (top, scroll, limit) = project(-20);
    assert_eq!((scroll, limit), (0, 200));
    assert_eq!(top.screen_point(0, 20.0, 20.0), (-500, -200));
    let (bottom, scroll, _) = project(800);
    assert_eq!(scroll, limit);
    assert_eq!(bottom.screen_point(0, 20.0, 20.0), (-500, 0));
}
