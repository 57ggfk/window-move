use super::*;
use crate::app::preview::Source;
use iced::mouse;

fn bounds_app(dark: bool) -> App {
    let mut app = sample();
    app.screens = vec![Screen {
        monitor: 1,
        rect: Rect {
            left: 0,
            top: 0,
            right: 600,
            bottom: 400,
        },
        work_rect: None,
        primary: true,
        dpi: 96,
    }];
    app.windows.clear();
    app.selected = None;
    app.layout_scroll = 0;
    app.direction = LayoutDirection::Portrait;
    app.layout_viewport = Size::new(640.0, 440.0);
    app.apply_choices(
        LanguageMode::English,
        if dark {
            ThemeMode::Dark
        } else {
            ThemeMode::Light
        },
    );
    app.system_dark = dark;
    app
}

fn add_maximized(app: &mut App, rect: Rect, preview: (u32, u32)) {
    app.windows.push(WindowInfo {
        hwnd: 1,
        pid: 1,
        title: "Fixture".into(),
        program: "fixture.exe".into(),
        screen: 0,
        rect,
        state: WindowState::Maximized,
        topmost: false,
    });
    let rgba = [32, 160, 96, 255].repeat((preview.0 * preview.1) as usize);
    let handle = iced::widget::image::Handle::from_rgba(preview.0, preview.1, rgba);
    app.previews.frames.insert(
        1,
        Preview {
            source: Source::Normal,
            list: handle.clone(),
            layout: handle,
            captured: true,
            icon: None,
        },
    );
}

fn render_layout(app: &App, size: Size, scale: f32) -> (Size<u32>, Vec<u8>) {
    render_cached(app, size, scale, &mut Cache::default())
}

fn render_cached(app: &App, size: Size, scale: f32, cache: &mut Cache) -> (Size<u32>, Vec<u8>) {
    let mut renderer = iced::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.0));
    let mut ui = UserInterface::build(
        app.layout_view(),
        size,
        std::mem::take(cache),
        &mut renderer,
    );
    let theme = app.palette().iced_theme();
    ui.draw(
        &mut renderer,
        &theme,
        &Style {
            text_color: theme.palette().text,
        },
        mouse::Cursor::Unavailable,
    );
    let pixels = Size::new((size.width * scale) as u32, (size.height * scale) as u32);
    let rgba = renderer.screenshot(pixels, scale, theme.palette().background);
    *cache = ui.into_cache();
    (pixels, rgba)
}

fn changed(rgba: &[u8], baseline: &[u8], pixels: Size<u32>, x: u32, y: u32) -> bool {
    let offset = ((y * pixels.width + x) * 4) as usize;
    rgba[offset..offset + 4] != baseline[offset..offset + 4]
}

fn diff_bounds(rgba: &[u8], baseline: &[u8], pixels: Size<u32>) -> Option<(u32, u32, u32, u32)> {
    let mut bounds: Option<(u32, u32, u32, u32)> = None;
    for y in 0..pixels.height {
        for x in 0..pixels.width {
            if !changed(rgba, baseline, pixels, x, y) {
                continue;
            }
            bounds = Some(match bounds {
                Some((left, top, right, bottom)) => {
                    (left.min(x), top.min(y), right.max(x), bottom.max(y))
                }
                None => (x, y, x, y),
            });
        }
    }
    bounds
}

fn pixel(rgba: &[u8], pixels: Size<u32>, x: u32, y: u32) -> [u8; 4] {
    let offset = ((y * pixels.width + x) * 4) as usize;
    rgba[offset..offset + 4].try_into().unwrap()
}

fn overlapping_cards(dark: bool) -> App {
    let mut app = bounds_app(dark);
    app.view
        .group
        .update(toggle_group::Event::Toggle(ViewMode::Layout));
    for (hwnd, left, color) in [
        (1, 0, [200, 20, 30, 255]),
        (2, 50, [30, 180, 40, 255]),
        (3, 100, [20, 70, 210, 255]),
    ] {
        app.windows.push(WindowInfo {
            hwnd,
            pid: 100,
            title: format!("Card {hwnd}"),
            program: "fixture.exe".into(),
            screen: 0,
            rect: Rect {
                left,
                top: 40,
                right: left + 300,
                bottom: 240,
            },
            state: WindowState::Normal,
            topmost: true,
        });
        let handle = iced::widget::image::Handle::from_rgba(300, 200, color.repeat(300 * 200));
        app.previews.frames.insert(
            hwnd,
            Preview {
                source: Source::Normal,
                list: handle.clone(),
                layout: handle,
                captured: true,
                icon: None,
            },
        );
    }
    app.z_order = app.windows.iter().rev().map(WindowInfo::target).collect();
    app
}

#[test]
fn three_overlapping_cards_compose_in_system_order() {
    use crate::app::menu_tests::layout_menu::send_messages;
    for dark in [false, true] {
        let mut app = overlapping_cards(dark);
        let size = app.layout_viewport;
        let mut cache = Cache::default();
        let mut input_cache = Cache::default();
        let point = Point::new(200., 150.);
        let generation = app.previews.generation;
        let original = app.windows.clone();
        let [a, b, c] = std::array::from_fn(|i| app.windows[i].target());
        let blue = [20, 70, 210, 255];
        for (order, color) in [
            ([c, b, a], blue),
            ([b, c, a], [30, 180, 40, 255]),
            ([a, b, c], [200, 20, 30, 255]),
        ] {
            app.selected = None;
            app.set_z_order(order.to_vec());
            let (pixels, rgba) = render_cached(&app, size, 1., &mut cache);
            assert_eq!(pixel(&rgba, pixels, 200, 150), color);
            let left = 20 + (order[0].hwnd as u32 - 1) * 50;
            assert_eq!(
                pixel(&rgba, pixels, left, 150),
                app.palette().card_border.into_rgba8()
            );
            let red_pin = (63..78).any(|y| {
                (left + 282..left + 298).any(|x| {
                    let [r, g, b, _] = pixel(&rgba, pixels, x, y);
                    r.saturating_sub(g.max(b)) > 45 && [r, g, b, 255] != color
                })
            });
            assert!(red_pin, "front pin should be visible");
            if order[0] == c {
                // The middle card's pin and right edge are both behind the blue image.
                for x in 352..370 {
                    assert_eq!(pixel(&rgba, pixels, x, 69), blue);
                }
            }
            let press = |button| iced::Event::Mouse(ButtonPressed(button));
            send_messages(&mut app, &mut input_cache, point, &[press(Button::Left)]);
            assert_eq!(app.drag.as_ref().unwrap().hwnd, order[0].hwnd);
            let _ = app.update(Message::DragEnd);
            send_messages(&mut app, &mut input_cache, point, &[press(Button::Right)]);
            assert!(app.menu.state.is_open_on(&order[0]));
            app.menu.cancel();
            assert_eq!(app.windows, original);
            assert_eq!(app.previews.generation, generation);
        }
    }
}

#[test]
fn transparent_margins_show_the_front_card_fill_over_the_back_image() {
    for dark in [false, true] {
        let mut app = overlapping_cards(dark);
        let frame = app.previews.frames.get_mut(&3).unwrap();
        frame.layout =
            iced::widget::image::Handle::from_rgba(80, 200, [20, 70, 210, 255].repeat(80 * 200));
        for scale in [1., 1.25, 1.5, 2.] {
            let (pixels, rgba) = render_layout(&app, app.layout_viewport, scale);
            let at = |x: f32| pixel(&rgba, pixels, (x * scale) as u32, (150. * scale) as u32);
            assert_eq!(at(100.), [30, 180, 40, 255]);
            assert_eq!(at(270.), [20, 70, 210, 255]);
            let fill = app.palette().card_bg;
            for (i, channel) in [fill.r, fill.g, fill.b].into_iter().enumerate() {
                let expected = channel * 255. * fill.a + at(100.)[i] as f32 * (1. - fill.a);
                assert!(at(180.)[i].abs_diff(expected.round() as u8) <= 2);
            }
        }
    }
}

#[test]
fn maximized_card_pixels_and_strokes_stay_inside_all_four_edges() {
    let size = Size::new(640.0, 440.0);
    for dark in [false, true] {
        for scale in [1.0, 1.5] {
            let baseline_app = bounds_app(dark);
            let (pixels, baseline) = render_layout(&baseline_app, size, scale);
            for preview in [(598, 398), (1200, 800)] {
                let mut app = bounds_app(dark);
                add_maximized(
                    &mut app,
                    Rect {
                        left: -8,
                        top: -8,
                        right: 608,
                        bottom: 408,
                    },
                    preview,
                );
                let card = crate::layout::layout_card_rect(&app.windows[0], &app.layout_geo().0);
                assert_eq!(
                    card,
                    Rect {
                        left: 20,
                        top: 20,
                        right: 620,
                        bottom: 420
                    }
                );
                let (rendered_pixels, rgba) = render_layout(&app, size, scale);
                assert_eq!(pixels, rendered_pixels);
                let bbox = diff_bounds(&rgba, &baseline, pixels).expect("card did not render");
                let min_x = (card.left as f32 * scale).floor() as u32;
                let min_y = (card.top as f32 * scale).floor() as u32;
                let max_x = (card.right as f32 * scale).ceil() as u32;
                let max_y = (card.bottom as f32 * scale).ceil() as u32;
                assert!(
                    bbox.0 >= min_x
                        && bbox.1 >= min_y
                        && bbox.2 < max_x
                        && bbox.3 < max_y,
                    "dark={dark} scale={scale} preview={preview:?} diff {bbox:?} escaped card ({min_x},{min_y})..({max_x},{max_y})"
                );

                let border = app.palette().card_border.into_rgba8();
                let mid_x = (((card.left + card.right) as f32 * 0.5) * scale).floor() as u32;
                let mid_y = (((card.top + card.bottom) as f32 * 0.5) * scale).floor() as u32;
                let top = ((card.top as f32 + 0.5) * scale).floor() as u32;
                let bottom = ((card.bottom as f32 - 0.5) * scale).floor() as u32;
                let left = ((card.left as f32 + 0.5) * scale).floor() as u32;
                let right = ((card.right as f32 - 0.5) * scale).floor() as u32;
                for (name, x, y) in [
                    ("top", mid_x, top),
                    ("bottom", mid_x, bottom),
                    ("left", left, mid_y),
                    ("right", right, mid_y),
                ] {
                    assert_eq!(
                        pixel(&rgba, pixels, x, y),
                        border,
                        "dark={dark} scale={scale} preview={preview:?} {name} edge"
                    );
                }
            }
        }
    }
}

#[test]
fn dimmed_maximized_card_strokes_stay_inside_the_card() {
    let size = Size::new(640.0, 440.0);
    for (dark, scale) in [(false, 1.0), (true, 1.5)] {
        let baseline_app = bounds_app(dark);
        let (pixels, baseline) = render_layout(&baseline_app, size, scale);
        let mut app = bounds_app(dark);
        app.query = "no-match".into();
        add_maximized(
            &mut app,
            Rect {
                left: -8,
                top: -8,
                right: 608,
                bottom: 408,
            },
            (1200, 800),
        );
        let card = crate::layout::layout_card_rect(&app.windows[0], &app.layout_geo().0);
        let (_, rgba) = render_layout(&app, size, scale);
        let bbox = diff_bounds(&rgba, &baseline, pixels).expect("card did not render");
        let min_x = (card.left as f32 * scale).floor() as u32;
        let min_y = (card.top as f32 * scale).floor() as u32;
        let max_x = (card.right as f32 * scale).ceil() as u32;
        let max_y = (card.bottom as f32 * scale).ceil() as u32;
        assert!(
            bbox.0 >= min_x
                && bbox.1 >= min_y
                && bbox.2 < max_x
                && bbox.3 < max_y,
            "dark={dark} scale={scale} diff {bbox:?} escaped card ({min_x},{min_y})..({max_x},{max_y})"
        );
    }
}

#[test]
fn empty_maximized_intersection_renders_no_pixels() {
    let size = Size::new(640.0, 440.0);
    let baseline_app = bounds_app(false);
    let (_, baseline) = render_layout(&baseline_app, size, 1.0);
    let mut app = baseline_app;
    add_maximized(
        &mut app,
        Rect {
            left: 2000,
            top: 2000,
            right: 2400,
            bottom: 2300,
        },
        (1, 1),
    );
    let card = crate::layout::layout_card_rect(&app.windows[0], &app.layout_geo().0);
    assert!(card.width() <= 0 || card.height() <= 0);
    let (_, rgba) = render_layout(&app, size, 1.0);
    assert_eq!(rgba, baseline);
}

#[test]
fn tiny_maximized_card_clamps_its_stroke_to_the_card_pixels() {
    let size = Size::new(640.0, 440.0);
    let baseline_app = bounds_app(true);
    let (pixels, baseline) = render_layout(&baseline_app, size, 1.0);
    let mut app = baseline_app;
    add_maximized(
        &mut app,
        Rect {
            left: 100,
            top: 100,
            right: 101,
            bottom: 101,
        },
        (1, 1),
    );
    let card = crate::layout::layout_card_rect(&app.windows[0], &app.layout_geo().0);
    assert_eq!(
        card,
        Rect {
            left: 120,
            top: 120,
            right: 121,
            bottom: 121
        }
    );
    let (_, rgba) = render_layout(&app, size, 1.0);
    assert_eq!(
        diff_bounds(&rgba, &baseline, pixels),
        Some((120, 120, 120, 120))
    );
    assert_eq!(
        pixel(&rgba, pixels, 120, 120),
        app.palette().card_border.into_rgba8()
    );
}
