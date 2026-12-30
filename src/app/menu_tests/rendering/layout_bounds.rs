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
    let mut renderer = iced::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.0));
    let mut ui = UserInterface::build(app.layout_view(), size, Cache::default(), &mut renderer);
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
