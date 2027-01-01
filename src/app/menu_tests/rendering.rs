use super::*;
use crate::i18n::Language;
use crate::templates::LayoutTemplate;
use iced::advanced::renderer::{Headless, Style};
use iced_runtime::{user_interface::Cache, UserInterface};

mod compact_icons;
mod drag_panel;
mod foreground_border;
mod layout_bounds;
mod layout_scrollbar;
mod range_select;

fn scenario() -> App {
    let mut app = sample();
    app.screens[1].rect = Rect {
        left: -1600,
        top: -120,
        right: 0,
        bottom: 780,
    };
    app.screens[1].dpi = 144;
    app.windows[1].screen = 1;
    app.windows[1].rect = Rect {
        left: -1400,
        top: 100,
        right: -600,
        bottom: 600,
    };
    app.windows[0].title =
        "Fixture 11 — Long document title with a lengthy suffix · 測試視窗標題與搜尋結果".into();
    app.selected = Some(11);
    let defaults = crate::settings::Settings::default();
    app.configured = [
        defaults.toggle,
        defaults.move_foreground,
        defaults.hide_foreground,
    ];
    app.manager_topmost = true;
    app
}

fn draw(app: &App, size: Size, scale: f32, name: &str) -> Vec<u8> {
    draw_at(app, size, scale, name, mouse::Cursor::Unavailable)
}

fn draw_at(app: &App, size: Size, scale: f32, name: &str, cursor: mouse::Cursor) -> Vec<u8> {
    draw_with_cache_at(app, size, scale, name, Cache::default(), cursor)
}

fn draw_with_cache(app: &App, size: Size, scale: f32, name: &str, cache: Cache) -> Vec<u8> {
    draw_with_cache_at(app, size, scale, name, cache, mouse::Cursor::Unavailable)
}

fn draw_with_cache_at(
    app: &App,
    size: Size,
    scale: f32,
    name: &str,
    cache: Cache,
    cursor: mouse::Cursor,
) -> Vec<u8> {
    let mut renderer = iced::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.));
    let mut ui = UserInterface::build(app.view(), size, cache, &mut renderer);
    let theme = app.palette().iced_theme();
    let mut messages = Vec::new();
    let _ = ui.update(
        &[iced::Event::Window(iced::window::Event::RedrawRequested(
            iced::time::Instant::now(),
        ))],
        cursor,
        &mut renderer,
        &mut clipboard::Null,
        &mut messages,
    );
    ui.draw(
        &mut renderer,
        &theme,
        &Style {
            text_color: theme.palette().text,
        },
        cursor,
    );
    let pixels = Size::new((size.width * scale) as u32, (size.height * scale) as u32);
    let rgba = renderer.screenshot(pixels, scale, theme.palette().background);
    assert_eq!(rgba.len(), (pixels.width * pixels.height * 4) as usize);
    save(name, pixels, &rgba);
    rgba
}

fn save(name: &str, pixels: Size<u32>, rgba: &[u8]) {
    if let Some(folder) = std::env::var_os("WM_UI_SHOTS") {
        let path = std::path::PathBuf::from(folder);
        std::fs::create_dir_all(&path).unwrap();
        std::fs::write(
            path.join(format!("{name}-{}x{}.rgba", pixels.width, pixels.height)),
            rgba,
        )
        .unwrap();
    }
}

fn pushpin_pixels(edge: u32, scale: f32, dark: bool) -> (Size<u32>, Vec<u8>) {
    let logical = edge as f32;
    let mut renderer = iced::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.0));
    let pin = iced::widget::svg(preview::pushpin())
        .width(logical)
        .height(logical);
    let mut ui: UserInterface<Message, iced::Theme, iced::Renderer> = UserInterface::build(
        pin,
        Size::new(logical, logical),
        Cache::default(),
        &mut renderer,
    );
    let theme = if dark {
        iced::Theme::Dark
    } else {
        iced::Theme::Light
    };
    ui.draw(
        &mut renderer,
        &theme,
        &Style {
            text_color: theme.palette().text,
        },
        mouse::Cursor::Unavailable,
    );
    let physical = Size::new(
        (logical * scale).round() as u32,
        (logical * scale).round() as u32,
    );
    let background = if dark {
        iced::Color::from_rgb8(25, 35, 49)
    } else {
        iced::Color::WHITE
    };
    let rgba = renderer.screenshot(physical, scale, background);
    (physical, rgba)
}

#[derive(Debug)]
struct PinMetrics {
    bbox: Option<(u32, u32, u32, u32)>,
    changed: usize,
    red: usize,
    needle: usize,
}

fn pin_metrics(rgba: &[u8], size: Size<u32>, background: [u8; 3]) -> PinMetrics {
    let mut bbox: Option<(u32, u32, u32, u32)> = None;
    let mut changed = 0;
    let mut red = 0;
    let mut needle = 0;
    let dark_background =
        u16::from(background[0]) + u16::from(background[1]) + u16::from(background[2]) < 300;
    for y in 0..size.height {
        for x in 0..size.width {
            let offset = ((y * size.width + x) * 4) as usize;
            let pixel = [rgba[offset], rgba[offset + 1], rgba[offset + 2]];
            if !pixel
                .iter()
                .zip(background)
                .any(|(channel, base)| channel.abs_diff(base) > 2)
            {
                continue;
            }
            changed += 1;
            bbox = Some(match bbox {
                Some((left, top, right, bottom)) => {
                    (left.min(x), top.min(y), right.max(x), bottom.max(y))
                }
                None => (x, y, x, y),
            });
            let (r, g, b) = (
                u16::from(pixel[0]),
                u16::from(pixel[1]),
                u16::from(pixel[2]),
            );
            if r > 90 && r > g + 35 && r > b + 35 {
                red += 1;
            }
            let spread = r.max(g).max(b) - r.min(g).min(b);
            let luma = (r * 30 + g * 59 + b * 11) / 100;
            if spread < 45 && ((dark_background && luma > 90) || (!dark_background && luma < 235)) {
                needle += 1;
            }
        }
    }
    PinMetrics {
        bbox,
        changed,
        red,
        needle,
    }
}

#[test]
fn pushpin_is_compact_and_crisp_at_small_sizes_and_dpi_scales() {
    assert!(preview::list_pin_edge(ThumbnailMode::Small) <= 16.0);
    assert!(preview::list_pin_edge(ThumbnailMode::Compact) <= 10.0);
    assert!(preview::layout_pin_edge(Size::new(120., 76.)) <= 16.0);
    for dark in [false, true] {
        let background = if dark { [25, 35, 49] } else { [255, 255, 255] };
        for edge in [16, 20, 24, 32, 40] {
            for scale in [1.0, 1.25, 1.5, 2.0] {
                let (size, rgba) = pushpin_pixels(edge, scale, dark);
                let metrics = pin_metrics(&rgba, size, background);
                let (left, top, right, bottom) = metrics
                    .bbox
                    .unwrap_or_else(|| panic!("missing pin at {edge}px, {scale}x, dark={dark}"));
                let width = right - left + 1;
                let height = bottom - top + 1;
                assert!(
                    metrics.red >= 8,
                    "pin lost red cap/skirt at {edge}px, {scale}x, dark={dark}: {metrics:?}"
                );
                assert!(
                    metrics.needle >= 1,
                    "pin lost needle at {edge}px, {scale}x, dark={dark}: {metrics:?}"
                );
                assert!(
                    width < size.width && height <= size.height,
                    "pin exceeds {edge}px box at {scale}x: {width}x{height} in {size:?}"
                );
                assert!(
                    metrics.changed * 100 / ((size.width * size.height) as usize) < 50,
                    "pin fills too much of the {edge}px box: {metrics:?}"
                );
                for (x, y) in [
                    (0, 0),
                    (size.width - 1, 0),
                    (0, size.height - 1),
                    (size.width - 1, size.height - 1),
                ] {
                    let offset = ((y * size.width + x) * 4) as usize;
                    assert_eq!(
                        &rgba[offset..offset + 3],
                        &background,
                        "pin background touches corner at {edge}px, {scale}x, dark={dark}"
                    );
                }
                if edge == 16 && scale == 1.0 {
                    assert!(
                        width <= 13 && height <= 16,
                        "pin frame did not tighten at 16px: {width}x{height}"
                    );
                }
            }
        }
    }

    let (size_1x, rgba_1x) = pushpin_pixels(16, 1.0, false);
    let (size_2x, rgba_2x) = pushpin_pixels(16, 2.0, false);
    let bbox_1x = pin_metrics(&rgba_1x, size_1x, [255, 255, 255])
        .bbox
        .unwrap();
    let bbox_2x = pin_metrics(&rgba_2x, size_2x, [255, 255, 255])
        .bbox
        .unwrap();
    let width_1x = bbox_1x.2 - bbox_1x.0 + 1;
    let width_2x = bbox_2x.2 - bbox_2x.0 + 1;
    let height_1x = bbox_1x.3 - bbox_1x.1 + 1;
    let height_2x = bbox_2x.3 - bbox_2x.1 + 1;
    assert!(
        width_2x.abs_diff(width_1x * 2) <= 4,
        "{width_1x} -> {width_2x}"
    );
    assert!(
        height_2x.abs_diff(height_1x * 2) <= 4,
        "{height_1x} -> {height_2x}"
    );
}

#[test]
#[ignore = "renders synthetic pushpin size fixtures with tiny-skia"]
fn render_pushpin_size_fixtures() {
    for dark in [false, true] {
        let theme = if dark { "dark" } else { "light" };
        for edge in [16, 20, 24, 32, 40] {
            for scale in [1.0, 2.0] {
                let (size, rgba) = pushpin_pixels(edge, scale, dark);
                save(
                    &format!("pushpin-size-{theme}-{edge}-{}", (scale * 100.0) as u32),
                    size,
                    &rgba,
                );
            }
        }
    }
}

#[test]
#[ignore = "renders synthetic pin fixtures with tiny-skia"]
fn render_pushpin_fixtures() {
    for (theme_name, dark) in [("light", false), ("dark", true)] {
        for (view_name, mode) in [("list", ViewMode::List), ("layout", ViewMode::Layout)] {
            for (scale_name, scale) in [("100", 1.0), ("125", 1.25), ("150", 1.5), ("200", 2.0)] {
                let mut app = scenario();
                app.apply_choices(
                    LanguageMode::English,
                    if dark {
                        ThemeMode::Dark
                    } else {
                        ThemeMode::Light
                    },
                );
                app.system_dark = dark;
                app.display_scale = scale;
                app.windows[0].topmost = true;
                app.windows[0].title = "Quarterly report — synthetic fixture".into();
                app.windows[0].program = "fixture-editor.exe".into();
                app.windows[1].topmost = false;
                app.windows[1].title = "Design review — synthetic fixture".into();
                app.windows[1].program = "fixture-viewer.exe".into();
                app.selected = None;
                app.view.group.update(toggle_group::Event::Toggle(mode));
                app.layout_viewport = Size::new(980., 560.);
                draw(
                    &app,
                    Size::new(980., 560.),
                    scale,
                    &format!("pushpin-{view_name}-{theme_name}-{scale_name}"),
                );
            }
        }
    }
}

const MAGENTA: [u8; 4] = [255, 0, 255, 255];

fn transparent_icon(side: u32, border: u32, color: [u8; 4]) -> iced::widget::image::Handle {
    let mut pixels = vec![0u8; (side * side * 4) as usize];
    for y in border..side.saturating_sub(border) {
        for x in border..side.saturating_sub(border) {
            let offset = ((y * side + x) * 4) as usize;
            pixels[offset..offset + 4].copy_from_slice(&color);
        }
    }
    iced::widget::image::Handle::from_rgba(side, side, pixels)
}

fn fixture_icon(side: u32) -> iced::widget::image::Handle {
    let mut pixels = vec![0u8; (side * side * 4) as usize];
    let radius = side as f32 * 0.22;
    for y in 0..side {
        for x in 0..side {
            let dx = if (x as f32) < radius {
                radius - x as f32 - 0.5
            } else if (x as f32) >= side as f32 - radius {
                x as f32 - (side as f32 - radius) + 0.5
            } else {
                0.0
            };
            let dy = if (y as f32) < radius {
                radius - y as f32 - 0.5
            } else if (y as f32) >= side as f32 - radius {
                y as f32 - (side as f32 - radius) + 0.5
            } else {
                0.0
            };
            if dx * dx + dy * dy > radius * radius {
                continue;
            }
            let t = (x + y) as f32 / (2 * side) as f32;
            let color = [
                (245.0 * (1.0 - t) + 40.0 * t) as u8,
                (150.0 * (1.0 - t) + 120.0 * t) as u8,
                (40.0 * (1.0 - t) + 235.0 * t) as u8,
                255,
            ];
            let offset = ((y * side + x) * 4) as usize;
            pixels[offset..offset + 4].copy_from_slice(&color);
        }
    }
    iced::widget::image::Handle::from_rgba(side, side, pixels)
}

fn pixel_at(rgba: &[u8], size: Size<u32>, x: u32, y: u32) -> [u8; 3] {
    let offset = ((y * size.width + x) * 4) as usize;
    [rgba[offset], rgba[offset + 1], rgba[offset + 2]]
}

fn color_bounds(
    rgba: &[u8],
    size: Size<u32>,
    region: (u32, u32, u32, u32),
    predicate: impl Fn([u8; 3]) -> bool,
) -> Option<(u32, u32, u32, u32)> {
    let (x0, y0, x1, y1) = region;
    let mut bounds: Option<(u32, u32, u32, u32)> = None;
    for y in y0.min(size.height)..y1.min(size.height) {
        for x in x0.min(size.width)..x1.min(size.width) {
            if !predicate(pixel_at(rgba, size, x, y)) {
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

fn changed_bounds(
    left: &[u8],
    right: &[u8],
    size: Size<u32>,
    region: (u32, u32, u32, u32),
) -> Option<(u32, u32, u32, u32)> {
    let (x0, y0, x1, y1) = region;
    let mut bounds: Option<(u32, u32, u32, u32)> = None;
    for y in y0.min(size.height)..y1.min(size.height) {
        for x in x0.min(size.width)..x1.min(size.width) {
            let offset = ((y * size.width + x) * 4) as usize;
            if left[offset..offset + 4] == right[offset..offset + 4] {
                continue;
            }
            bounds = Some(match bounds {
                Some((l, t, r, b)) => (l.min(x), t.min(y), r.max(x), b.max(y)),
                None => (x, y, x, y),
            });
        }
    }
    bounds
}

fn bounds_size(bounds: (u32, u32, u32, u32)) -> (u32, u32) {
    (bounds.2 - bounds.0 + 1, bounds.3 - bounds.1 + 1)
}

fn bounds_center(bounds: (u32, u32, u32, u32)) -> (f32, f32) {
    (
        (bounds.0 + bounds.2) as f32 / 2.0,
        (bounds.1 + bounds.3) as f32 / 2.0,
    )
}

fn magenta_bounds(
    rgba: &[u8],
    size: Size<u32>,
    region: (u32, u32, u32, u32),
) -> Option<(u32, u32, u32, u32)> {
    color_bounds(rgba, size, region, |pixel| {
        pixel[0] > 200 && pixel[1] < 80 && pixel[2] > 200
    })
}

fn red_bounds(
    rgba: &[u8],
    size: Size<u32>,
    region: (u32, u32, u32, u32),
) -> Option<(u32, u32, u32, u32)> {
    color_bounds(rgba, size, region, |pixel| {
        pixel[0] > 195 && pixel[1] < 85 && pixel[2] < 95
    })
}

fn fallback_blue_bounds(
    rgba: &[u8],
    size: Size<u32>,
    region: (u32, u32, u32, u32),
) -> Option<(u32, u32, u32, u32)> {
    color_bounds(rgba, size, region, |pixel| {
        pixel[0] < 150 && pixel[1] > 80 && pixel[2] > 190
    })
}

fn luma(pixel: [u8; 3]) -> u32 {
    u32::from(pixel[0]) * 30 + u32::from(pixel[1]) * 59 + u32::from(pixel[2]) * 11
}

fn failed_preview(icon: Option<iced::widget::image::Handle>) -> Preview {
    let empty = iced::widget::image::Handle::from_rgba(1, 1, vec![0; 4]);
    Preview {
        source: preview::Source::Normal,
        list: empty.clone(),
        layout: empty,
        captured: false,
        icon,
    }
}

fn icon_preview(icon: Option<iced::widget::image::Handle>) -> Preview {
    let empty = iced::widget::image::Handle::from_rgba(1, 1, vec![0; 4]);
    Preview {
        source: preview::Source::Icon,
        list: empty.clone(),
        layout: empty,
        captured: false,
        icon,
    }
}

fn placeholder_list_app(dark: bool) -> App {
    let mut app = scenario();
    app.windows.truncate(1);
    app.windows[0].title = "Fixture 11".into();
    app.windows[0].program = "fixture.exe".into();
    app.windows[0].state = WindowState::Normal;
    app.windows[0].topmost = false;
    app.selected = None;
    app.apply_choices(
        LanguageMode::English,
        if dark {
            ThemeMode::Dark
        } else {
            ThemeMode::Light
        },
    );
    app.system_dark = dark;
    app.thumb = ThumbnailMode::Large;
    app.display_scale = 1.0;
    app.previews.clear();
    app
}

fn list_thumb_rect(mode: ThumbnailMode) -> (u32, u32, u32, u32) {
    let (width, height) = match mode {
        ThumbnailMode::Large => (120, 68),
        ThumbnailMode::Small => (80, 46),
        ThumbnailMode::Compact => (32, 32),
    };
    let body = height.max(54);
    (16, 80 + 8 + (body - height) / 2, width, height)
}

fn layout_placeholder_app(dark: bool) -> App {
    let screen = Screen {
        monitor: 1,
        rect: Rect {
            left: 0,
            top: 0,
            right: 1000,
            bottom: 600,
        },
        primary: true,
        work_rect: None,
        dpi: 96,
    };
    let windows = [
        (
            11,
            Rect {
                left: 0,
                top: 0,
                right: 120,
                bottom: 76,
            },
        ),
        (
            22,
            Rect {
                left: 150,
                top: 0,
                right: 350,
                bottom: 126,
            },
        ),
        (
            33,
            Rect {
                left: 400,
                top: 0,
                right: 720,
                bottom: 200,
            },
        ),
    ]
    .into_iter()
    .map(|(hwnd, rect)| WindowInfo {
        hwnd,
        pid: 1,
        title: format!("Fixture {hwnd}"),
        program: "fixture.exe".into(),
        screen: 0,
        rect,
        state: WindowState::Normal,
        topmost: false,
    })
    .collect();
    let mut app = App {
        screens: vec![screen],
        windows,
        ..App::default()
    };
    app.apply_choices(
        LanguageMode::English,
        if dark {
            ThemeMode::Dark
        } else {
            ThemeMode::Light
        },
    );
    app.system_dark = dark;
    app.view
        .group
        .update(toggle_group::Event::Toggle(ViewMode::Layout));
    app.layout_viewport = Size::new(1040., 640.);
    app.display_scale = 1.0;
    app.previews.clear();
    app
}

fn render_layout_canvas(app: &App, size: Size, scale: f32, name: &str) -> Vec<u8> {
    use iced::advanced::renderer::{Headless, Style};
    use iced_runtime::{user_interface::Cache, UserInterface};
    let theme = app.palette().iced_theme();
    let mut renderer = iced::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.));
    let mut ui = UserInterface::build(
        iced::Element::new(app.layout_canvas()),
        size,
        Cache::default(),
        &mut renderer,
    );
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
    save(name, pixels, &rgba);
    rgba
}

#[test]
fn list_placeholder_icons_are_centered_and_capped_for_rows_and_states() {
    let icon32 = transparent_icon(32, 2, MAGENTA);
    let icon16 = transparent_icon(16, 1, MAGENTA);
    let size = Size::new(900., 420.);
    let pixels = Size::new(900, 420);
    for (mode, cap) in [
        (ThumbnailMode::Large, 32u32),
        (ThumbnailMode::Small, 24),
        (ThumbnailMode::Compact, 32),
    ] {
        let (tx, ty, tw, th) = list_thumb_rect(mode);
        let expected = (tx as f32 + tw as f32 / 2.0, ty as f32 + th as f32 / 2.0);
        let region = (0, 60, 160, 200);
        for state in ["waiting", "failed32", "failed16", "minimized"] {
            let mut app = placeholder_list_app(false);
            app.thumb = mode;
            match state {
                "waiting" => {}
                "failed32" => {
                    let frame = if mode == ThumbnailMode::Compact {
                        icon_preview(Some(icon32.clone()))
                    } else {
                        failed_preview(Some(icon32.clone()))
                    };
                    app.previews.frames.insert(11, frame);
                }
                "failed16" => {
                    let frame = if mode == ThumbnailMode::Compact {
                        icon_preview(Some(icon16.clone()))
                    } else {
                        failed_preview(Some(icon16.clone()))
                    };
                    app.previews.frames.insert(11, frame);
                }
                "minimized" => {
                    app.windows[0].state = WindowState::Minimized;
                    app.previews
                        .frames
                        .insert(11, icon_preview(Some(icon32.clone())));
                }
                _ => unreachable!(),
            }
            let rgba = draw(
                &app,
                size,
                1.,
                &format!("list-placeholder-{mode:?}-{state}"),
            );
            if state == "waiting" {
                let bounds = fallback_blue_bounds(&rgba, pixels, region)
                    .unwrap_or_else(|| panic!("{mode:?} {state}: missing vector fallback"));
                let (width, height) = bounds_size(bounds);
                assert!(
                    width <= cap && height <= cap && width + 8 >= cap,
                    "{mode:?} {state}: fallback {width}x{height} for cap {cap}"
                );
                let (cx, cy) = bounds_center(bounds);
                assert!(
                    (cx - expected.0).abs() <= 1.5 && (cy - expected.1).abs() <= 1.5,
                    "{mode:?} {state}: center ({cx}, {cy}) vs {expected:?}"
                );
            } else {
                let bounds = magenta_bounds(&rgba, pixels, region)
                    .unwrap_or_else(|| panic!("{mode:?} {state}: missing application icon"));
                let (width, height) = bounds_size(bounds);
                assert!(
                    width <= cap && height <= cap,
                    "{mode:?} {state}: icon {width}x{height} exceeds {cap}"
                );
                let visible = match state {
                    "failed16" => 14,
                    _ if cap == 24 => 21,
                    _ => 28,
                };
                assert!(
                    width + 1 >= visible && width <= visible + 1,
                    "{mode:?} {state}: visible width {width}, expected about {visible}"
                );
                let (cx, cy) = bounds_center(bounds);
                assert!(
                    (cx - expected.0).abs() <= 1.5 && (cy - expected.1).abs() <= 1.5,
                    "{mode:?} {state}: center ({cx}, {cy}) vs {expected:?}"
                );
            }
        }
    }
}

#[test]
fn list_placeholder_themes_and_scale_keep_native_icon_size() {
    let icon16 = transparent_icon(16, 1, MAGENTA);
    let size = Size::new(900., 420.);
    for dark in [false, true] {
        for mode in [
            ThumbnailMode::Large,
            ThumbnailMode::Small,
            ThumbnailMode::Compact,
        ] {
            let scale = if dark { 2.0 } else { 1.0 };
            let mut app = placeholder_list_app(dark);
            app.thumb = mode;
            app.display_scale = scale;
            app.windows[0].state = WindowState::Minimized;
            app.previews
                .frames
                .insert(11, icon_preview(Some(icon16.clone())));
            let rgba = draw(
                &app,
                size,
                scale,
                &format!("list-theme-{mode:?}-{dark}-{scale}"),
            );
            let pixels = Size::new((size.width * scale) as u32, (size.height * scale) as u32);
            let (tx, ty, tw, th) = list_thumb_rect(mode);
            let region = (
                (tx as f32 * scale) as u32,
                (ty as f32 * scale) as u32,
                ((tx + tw) as f32 * scale) as u32,
                ((ty + th) as f32 * scale) as u32,
            );
            let bounds = magenta_bounds(&rgba, pixels, region)
                .unwrap_or_else(|| panic!("{mode:?} dark={dark} scale={scale}: missing icon"));
            let (width, height) = bounds_size(bounds);
            assert!(
                width <= 15 && height <= 15,
                "{mode:?} dark={dark} scale={scale}: 16px source upscaled to {width}x{height}"
            );
            let (cx, cy) = bounds_center(bounds);
            let expected = (
                (tx as f32 + tw as f32 / 2.0) * scale,
                (ty as f32 + th as f32 / 2.0) * scale,
            );
            assert!(
                (cx - expected.0).abs() <= 2.0 && (cy - expected.1).abs() <= 2.0,
                "{mode:?} dark={dark} scale={scale}: center ({cx}, {cy}) vs {expected:?}"
            );
            let corner = pixel_at(&rgba, pixels, region.0 + 2, region.1 + 2);
            let brightness = luma(corner) / 100;
            if dark {
                assert!(
                    brightness < 150,
                    "{mode:?}: dark placeholder used light surface {corner:?}"
                );
                let white = rgba
                    .chunks_exact(4)
                    .filter(|pixel| pixel[0] > 240 && pixel[1] > 240 && pixel[2] > 240)
                    .count();
                assert!(
                    white * 100 / ((pixels.width * pixels.height) as usize) < 20,
                    "{mode:?}: dark theme still paints a white page"
                );
            } else {
                assert!(
                    brightness > 150,
                    "{mode:?}: light placeholder surface was dark {corner:?}"
                );
            }
        }
    }
}

#[test]
fn list_placeholder_pins_stay_in_the_top_right_without_covering_icons() {
    let icon = transparent_icon(32, 2, MAGENTA);
    let size = Size::new(900., 420.);
    let pixels = Size::new(900, 420);
    for (mode, pin) in [
        (ThumbnailMode::Large, 18u32),
        (ThumbnailMode::Small, 16),
        (ThumbnailMode::Compact, 10),
    ] {
        let mut app = placeholder_list_app(false);
        app.thumb = mode;
        app.windows[0].topmost = true;
        let frame = if mode == ThumbnailMode::Compact {
            icon_preview(Some(icon.clone()))
        } else {
            failed_preview(Some(icon.clone()))
        };
        app.previews.frames.insert(11, frame);
        let rgba = draw(&app, size, 1., &format!("list-pin-placeholder-{mode:?}"));
        let (tx, ty, tw, th) = list_thumb_rect(mode);
        let region = (tx, ty, tx + tw, ty + th);
        let red =
            red_bounds(&rgba, pixels, region).unwrap_or_else(|| panic!("{mode:?}: missing pin"));
        let (rw, rh) = bounds_size(red);
        assert!(rw <= pin && rh <= pin, "{mode:?}: pin {rw}x{rh} > {pin}");
        assert!(
            red.0 >= tx + tw / 2 && red.1 <= ty + 8,
            "{mode:?}: pin {red:?} is not top-right"
        );
        assert!(
            red.2 < tx + tw && red.3 < ty + th,
            "{mode:?}: pin {red:?} escaped the thumbnail"
        );
        let magenta = magenta_bounds(&rgba, pixels, region).unwrap();
        if mode != ThumbnailMode::Compact {
            let overlap = red.0 <= magenta.2
                && red.2 >= magenta.0
                && red.1 <= magenta.3
                && red.3 >= magenta.1;
            assert!(!overlap, "{mode:?}: pin {red:?} overlaps icon {magenta:?}");
        }
    }
}

#[test]
fn layout_placeholder_icons_adapt_to_card_size_and_pins_stay_clear() {
    let icon = transparent_icon(32, 2, MAGENTA);
    let size = Size::new(1040., 640.);
    let pixels = Size::new(1040, 640);
    for dark in [false, true] {
        let mut app = layout_placeholder_app(dark);
        for hwnd in [11, 22, 33] {
            app.previews
                .frames
                .insert(hwnd, failed_preview(Some(icon.clone())));
        }
        let rgba = render_layout_canvas(&app, size, 1.0, &format!("layout-placeholder-{dark}"));
        let geometry = app.layout_geo().0;
        for win in &app.windows {
            let card = crate::layout::layout_card_rect(win, &geometry);
            let region = (
                card.left as u32,
                card.top as u32,
                card.right as u32,
                card.bottom as u32,
            );
            let bounds = magenta_bounds(&rgba, pixels, region)
                .unwrap_or_else(|| panic!("dark={dark} hwnd={}: missing icon", win.hwnd));
            let (width, height) = bounds_size(bounds);
            let (cx, cy) = bounds_center(bounds);
            match win.hwnd {
                11 => {
                    assert!(
                        (18..=24).contains(&width) && (18..=24).contains(&height),
                        "dark={dark} small: {width}x{height}"
                    );
                    assert!(
                        (cx - (card.left as f32 + card.width() as f32 / 2.0)).abs() <= 1.5
                            && (cy - (card.top as f32 + card.height() as f32 / 2.0)).abs() <= 1.5,
                        "dark={dark} small: center ({cx}, {cy}) card {card:?}"
                    );
                }
                22 => {
                    assert!(
                        (15..=20).contains(&width) && (15..=20).contains(&height),
                        "dark={dark} medium: {width}x{height}"
                    );
                    assert!(
                        (card.left as u32 + 6..=card.left as u32 + 8).contains(&bounds.0)
                            && (card.top as u32 + 4..=card.top as u32 + 6).contains(&bounds.1),
                        "dark={dark} medium: icon {bounds:?} card {card:?}"
                    );
                    assert!(
                        cy < card.top as f32 + 30.0,
                        "dark={dark} medium: icon left the titlebar"
                    );
                }
                33 => {
                    assert!(
                        (18..=24).contains(&width) && (18..=24).contains(&height),
                        "dark={dark} large: {width}x{height}"
                    );
                    assert!(
                        (card.left as u32 + 7..=card.left as u32 + 9).contains(&bounds.0)
                            && (card.top as u32 + 4..=card.top as u32 + 7).contains(&bounds.1),
                        "dark={dark} large: icon {bounds:?} card {card:?}"
                    );
                    assert!(
                        cy < card.top as f32 + 32.0,
                        "dark={dark} large: icon left the titlebar"
                    );
                }
                _ => unreachable!(),
            }
        }
        let small = crate::layout::layout_card_rect(&app.windows[0], &geometry);
        let corner = pixel_at(&rgba, pixels, small.left as u32 + 8, small.top as u32 + 60);
        let brightness = luma(corner) / 100;
        if dark {
            assert!(brightness < 150, "dark placeholder corner {corner:?}");
        } else {
            assert!(brightness > 150, "light placeholder corner {corner:?}");
        }
    }

    let mut app = layout_placeholder_app(false);
    let rgba = render_layout_canvas(&app, size, 1.0, "layout-placeholder-fallback");
    let geometry = app.layout_geo().0;
    for win in &app.windows {
        let card = crate::layout::layout_card_rect(win, &geometry);
        let region = (
            card.left as u32,
            card.top as u32,
            card.right as u32,
            card.bottom as u32,
        );
        let bounds = fallback_blue_bounds(&rgba, pixels, region)
            .unwrap_or_else(|| panic!("hwnd={}: missing vector fallback", win.hwnd));
        let (width, height) = bounds_size(bounds);
        let (cx, cy) = bounds_center(bounds);
        match win.hwnd {
            11 => {
                assert!(
                    (16..=24).contains(&width) && (16..=24).contains(&height),
                    "small fallback {width}x{height}"
                );
                assert!(
                    (cx - (card.left as f32 + card.width() as f32 / 2.0)).abs() <= 1.5
                        && (cy - (card.top as f32 + card.height() as f32 / 2.0)).abs() <= 1.5,
                    "small fallback center ({cx}, {cy}) card {card:?}"
                );
            }
            22 | 33 => {
                let (expected_x, edge) = if win.hwnd == 22 {
                    (card.left as f32 + 6.0, 20u32)
                } else {
                    (card.left as f32 + 7.0, 24u32)
                };
                assert!(
                    width <= edge && height <= edge,
                    "fallback {win:?}: {width}x{height} > {edge}"
                );
                assert!(
                    (bounds.0 as f32 - expected_x).abs() <= 1.5
                        && (bounds.1 as f32 - (card.top as f32 + 4.0)).abs() <= 1.5,
                    "fallback {win:?}: {bounds:?} card {card:?}"
                );
            }
            _ => unreachable!(),
        }
    }

    app.previews
        .frames
        .insert(22, failed_preview(Some(icon.clone())));
    app.previews
        .frames
        .insert(33, failed_preview(Some(icon.clone())));
    app.windows[1].topmost = true;
    app.windows[2].topmost = true;
    let rgba = render_layout_canvas(&app, size, 1.0, "layout-placeholder-pinned");
    for (index, pin) in [(1usize, 20u32), (2usize, 24u32)] {
        let card = crate::layout::layout_card_rect(&app.windows[index], &geometry);
        let region = (
            card.left as u32,
            card.top as u32,
            card.right as u32,
            card.bottom as u32,
        );
        let red = red_bounds(&rgba, pixels, region)
            .unwrap_or_else(|| panic!("card {index}: missing pin"));
        let (rw, rh) = bounds_size(red);
        assert!(
            rw <= pin && rh <= pin,
            "card {index}: pin {rw}x{rh} > {pin}"
        );
        assert!(
            red.0 >= card.left as u32 + card.width() as u32 / 2
                && red.2 < card.right as u32
                && red.3 < card.bottom as u32,
            "card {index}: pin {red:?} not top-right within {card:?}"
        );
        let magenta = magenta_bounds(&rgba, pixels, region).unwrap();
        let overlap =
            red.0 <= magenta.2 && red.2 >= magenta.0 && red.1 <= magenta.3 && red.3 >= magenta.1;
        assert!(
            !overlap,
            "card {index}: pin {red:?} overlaps icon {magenta:?}"
        );
    }
}

#[test]
#[ignore = "renders synthetic placeholder icon fixtures with tiny-skia"]
fn render_placeholder_icon_fixtures() {
    let icon32 = fixture_icon(32);
    let icon16 = fixture_icon(16);
    let regular = Size::new(980., 560.);
    let narrow = Size::new(480., 360.);
    for (theme_name, dark) in [("light", false), ("dark", true)] {
        for (mode_name, mode) in [
            ("large", ThumbnailMode::Large),
            ("small", ThumbnailMode::Small),
            ("compact", ThumbnailMode::Compact),
        ] {
            let mut waiting = placeholder_list_app(dark);
            waiting.thumb = mode;
            let waiting_rgba = draw(
                &waiting,
                regular,
                1.,
                &format!("placeholder-list-{mode_name}-{theme_name}-waiting"),
            );
            let mut failed = placeholder_list_app(dark);
            failed.thumb = mode;
            let frame = if mode == ThumbnailMode::Compact {
                icon_preview(Some(icon32.clone()))
            } else {
                failed_preview(Some(icon32.clone()))
            };
            failed.previews.frames.insert(11, frame);
            let failed_rgba = draw(
                &failed,
                regular,
                1.,
                &format!("placeholder-list-{mode_name}-{theme_name}-failed"),
            );
            assert_ne!(waiting_rgba, failed_rgba);
            let mut minimized = placeholder_list_app(dark);
            minimized.thumb = mode;
            minimized.windows[0].state = WindowState::Minimized;
            minimized
                .previews
                .frames
                .insert(11, icon_preview(Some(icon32.clone())));
            draw(
                &minimized,
                regular,
                1.,
                &format!("placeholder-list-{mode_name}-{theme_name}-minimized"),
            );
            let mut pinned = placeholder_list_app(dark);
            pinned.thumb = mode;
            pinned.windows[0].topmost = true;
            let frame = if mode == ThumbnailMode::Compact {
                icon_preview(Some(icon32.clone()))
            } else {
                failed_preview(Some(icon32.clone()))
            };
            pinned.previews.frames.insert(11, frame);
            draw(
                &pinned,
                regular,
                1.,
                &format!("placeholder-list-{mode_name}-{theme_name}-pinned"),
            );
        }
        for (scale_name, scale) in [("100", 1.0), ("125", 1.25), ("150", 1.5), ("200", 2.0)] {
            let mut app = placeholder_list_app(dark);
            app.display_scale = scale;
            app.previews
                .frames
                .insert(11, failed_preview(Some(icon16.clone())));
            draw(
                &app,
                regular,
                scale,
                &format!("placeholder-list-{theme_name}-scale-{scale_name}"),
            );
        }
    }
    for (lang_name, mode) in [
        ("zhcn", LanguageMode::SimplifiedChinese),
        ("zhtw", LanguageMode::TraditionalChinese),
        ("en", LanguageMode::English),
    ] {
        for (theme_name, dark) in [("light", false), ("dark", true)] {
            let mut app = placeholder_list_app(dark);
            app.apply_choices(
                mode,
                if dark {
                    ThemeMode::Dark
                } else {
                    ThemeMode::Light
                },
            );
            app.system_dark = dark;
            app.windows[0].title = "Quarterly report — 合成占位夹具".into();
            app.previews
                .frames
                .insert(11, failed_preview(Some(icon32.clone())));
            draw(
                &app,
                narrow,
                1.,
                &format!("placeholder-narrow-list-{lang_name}-{theme_name}"),
            );
        }
    }
    for (theme_name, dark) in [("light", false), ("dark", true)] {
        let waiting = layout_placeholder_app(dark);
        let waiting_rgba = render_layout_canvas(
            &waiting,
            Size::new(1040., 640.),
            1.,
            &format!("placeholder-layout-{theme_name}-waiting"),
        );
        let mut failed = layout_placeholder_app(dark);
        for hwnd in [11, 22, 33] {
            failed
                .previews
                .frames
                .insert(hwnd, failed_preview(Some(icon32.clone())));
        }
        let failed_rgba = render_layout_canvas(
            &failed,
            Size::new(1040., 640.),
            1.,
            &format!("placeholder-layout-{theme_name}-failed"),
        );
        assert_ne!(waiting_rgba, failed_rgba);
        failed.windows[1].topmost = true;
        failed.windows[2].topmost = true;
        render_layout_canvas(
            &failed,
            Size::new(1040., 640.),
            1.,
            &format!("placeholder-layout-{theme_name}-pinned"),
        );
        let mut scaled = layout_placeholder_app(dark);
        scaled.display_scale = 1.5;
        for hwnd in [11, 22, 33] {
            scaled
                .previews
                .frames
                .insert(hwnd, failed_preview(Some(icon32.clone())));
        }
        render_layout_canvas(
            &scaled,
            Size::new(1040., 640.),
            1.5,
            &format!("placeholder-layout-{theme_name}-scale-150"),
        );
    }
    for (lang_name, mode) in [
        ("zhcn", LanguageMode::SimplifiedChinese),
        ("zhtw", LanguageMode::TraditionalChinese),
        ("en", LanguageMode::English),
    ] {
        let mut app = layout_placeholder_app(false);
        app.apply_choices(mode, ThemeMode::Light);
        app.system_dark = false;
        app.windows[0].title = "Quarterly report — 合成占位夹具".into();
        app.windows[1].title = "Design review — 合成占位夹具".into();
        app.windows[2].title = "Fixture 33".into();
        for hwnd in [11, 22, 33] {
            app.previews
                .frames
                .insert(hwnd, failed_preview(Some(icon32.clone())));
        }
        app.layout_viewport = Size::new(230., 250.);
        draw(
            &app,
            narrow,
            1.,
            &format!("placeholder-narrow-layout-{lang_name}"),
        );
    }
}

mod strip;

#[test]
#[ignore = "renders synthetic fixtures with tiny-skia"]
fn render_manager_fixtures() {
    let narrow = Size::new(480., 320.);
    let regular = Size::new(1080., 760.);
    let mut app = scenario();
    draw(&app, regular, 1., "actions");
    draw(&app, narrow, 1., "small");
    app.settings = Some(view::Section::ForegroundHotKey);
    app.status = app
        .tr("update_available")
        .replace("{latest}", "2.0")
        .replace("{current}", "1.0");
    draw(&app, narrow, 1., "settings");
    draw(&app, regular, 1., "preferences");
    for lang in [Language::ZhCn, Language::ZhTw, Language::En] {
        let mut settings = scenario();
        settings.language = lang;
        settings.view.tools = view::tools(lang);
        settings.settings = Some(view::Section::ForegroundHotKey);
        settings.system_dark = lang == Language::ZhTw;
        if settings.system_dark {
            settings.close_action = crate::settings::CloseAction::Exit;
        }
        draw(&settings, regular, 1., &format!("close-action-{lang:?}"));
    }
    app.settings = None;
    app.status.clear();
    open_templates(&mut app);
    draw(&app, regular, 1., "templates");
    draw(&app, narrow, 1., "templates-small");
    app.menu.cancel();
    press_row(&mut app, 0, Button::Right);
    draw(&app, regular, 1., "context");
    draw(&app, narrow, 1., "context-small");
    app.menu.cancel();
    app.hidden_panel = true;
    draw(&app, regular, 1., "hidden-panel-empty");
    for (index, title) in [(1, "Quarterly report"), (2, "Private draft")] {
        app.hidden
            .insert(crate::hidden::HiddenWindow::from_capture(
                0x1000 + index,
                400 + index as u32,
                title.into(),
                "editor.exe".into(),
                0,
                1,
                Rect {
                    left: 120,
                    top: 80,
                    right: 720,
                    bottom: 520,
                },
                crate::hidden::HiddenPlacement::default(),
                WindowState::Normal,
                false,
            ))
            .unwrap();
    }
    app.hidden_selected
        .insert(app.hidden.get(0x1001).unwrap().id());
    draw(&app, regular, 1., "hidden-panel");
    draw(&app, narrow, 1., "hidden-panel-small");
    app.privacy_mode = PrivacyMode::Hidden;
    draw(&app, regular, 1., "hidden-panel-private");
    app.privacy_mode = PrivacyMode::Normal;
    app.hidden_panel = false;
    app.apply_choices(LanguageMode::TraditionalChinese, ThemeMode::System);
    app.system_dark = true;
    let _ = app.update(Message::ListPress(11));
    let _ = app.update(Message::ControlPressed(true));
    let _ = app.update(Message::ListPress(22));
    draw(&app, regular, 1., "batch");
    let _ = app.update(Message::BatchMovePreview(0));
    draw(&app, narrow, 1.5, "preview");
    let mut app = scenario();
    app.apply_choices(LanguageMode::SimplifiedChinese, ThemeMode::System);
    app.system_dark = true;
    app.view
        .group
        .update(toggle_group::Event::Toggle(ViewMode::Layout));
    draw(&app, Size::new(1440., 900.), 1.25, "layout");
    app.view
        .group
        .update(toggle_group::Event::Toggle(ViewMode::List));
    app.selected = None;
    app.windows.clear();
    draw(&app, narrow, 1., "empty");
    app.query = "nonmatching".into();
    draw(&app, narrow, 1., "no-results");
    for lang in [Language::ZhCn, Language::ZhTw, Language::En] {
        let mut app = scenario();
        app.language = lang;
        app.view = ViewSelector::new(lang, app.view.mode(), app.view.theme());
        app.settings = Some(view::Section::ForegroundHotKey);
        let message = app
            .tr("update_available")
            .replace("{latest}", "1.0.1")
            .replace("{current}", "1.0.0");
        app.status = format!("{message}\n{message}\n{message}");
        app.system_dark = lang == Language::ZhTw;
        draw(
            &app,
            Size::new(480., 320.),
            1.5,
            &format!("settings-long-{lang:?}"),
        );
    }
}

#[test]
#[ignore = "renders synthetic ignore and arrange fixtures with tiny-skia"]
fn render_ignore_and_arrange_fixtures() {
    let regular = Size::new(1080., 760.);
    let mut app = scenario();
    app.settings = Some(view::Section::ForegroundHotKey);
    app.ignore_rules =
        crate::ignore::parse_rules("program:editor.exe; title:secret; window:notes.exe|Draft");
    app.ignore_input = crate::ignore::serialize_rules(&app.ignore_rules).join(";");
    draw(&app, Size::new(1080., 1600.), 1., "ignore-settings");
    app.settings = None;
    press_row(&mut app, 0, Button::Right);
    draw(&app, regular, 1., "ignore-context");
    app.menu.cancel();

    let rect = app.windows[0].rect;
    for hwnd in [33, 44, 55, 66, 77, 88] {
        app.windows.push(WindowInfo {
            hwnd,
            title: format!("Fixture {hwnd}"),
            screen: 0,
            rect,
            ..app.windows[0].clone()
        });
    }
    app.windows
        .iter_mut()
        .find(|win| win.hwnd == 77)
        .unwrap()
        .state = WindowState::Minimized;
    app.windows
        .iter_mut()
        .find(|win| win.hwnd == 88)
        .unwrap()
        .topmost = true;
    app.select_window(11, false);
    let _ = app.update(Message::ArrangeCurrentPreview(LayoutTemplate::Stack));
    draw(&app, regular, 1., "arrange-current-preview");
    app.cancel_arrange();

    app.select_window(11, false);
    app.select_window(22, true);
    app.select_window(33, true);
    let _ = app.update(Message::ArrangeSelectedPreview(LayoutTemplate::Cascade));
    draw(&app, regular, 1., "arrange-selected-preview");
}

// Replay the locked tiny-skia compositor's damage pass into a retained buffer.
// A fresh Headless::screenshot alone cannot catch shadows outside a dirty rect.
#[test]
fn partial_redraw_preserves_untouched_pixels() {
    use iced::advanced::graphics::{damage, Viewport};
    use iced::Rectangle;
    let size = Size::new(900, 480);
    let viewport = Viewport::with_physical_size(size, 1.);
    let bounds = Rectangle::with_size(viewport.logical_size());
    let mut app = scenario();
    app.thumb = ThumbnailMode::Compact;
    let theme = app.palette().iced_theme();
    let mut renderer = iced::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.));
    let mut buffer = tiny_skia::Pixmap::new(size.width, size.height).unwrap();
    let mut mask = tiny_skia::Mask::new(size.width, size.height).unwrap();
    let mut cache = Cache::default();
    let mut last = Vec::new();
    let mut mismatches = Vec::new();
    let mut toolbar_pixels = None;
    for name in [
        "row",
        "menu",
        "submenu",
        "dismissed",
        "template-hover",
        "closed",
        "list-clear",
        "list-glass-pending",
        "layout-clear",
        "layout-glass-pending",
        "layout-hidden",
    ] {
        app.menu.cancel();
        if name == "menu" || name == "submenu" {
            press_row(&mut app, 0, Button::Right);
        }
        if name == "template-hover" {
            open_templates(&mut app);
        }
        if name.ends_with("-clear") {
            toolbar_pixels = None;
            app.thumb = ThumbnailMode::Large;
            app.privacy_mode = PrivacyMode::Normal;
            if name == "layout-clear" {
                app.view
                    .group
                    .update(toggle_group::Event::Toggle(ViewMode::Layout));
            }
            let handle = iced::widget::image::Handle::from_rgba(
                160,
                90,
                [255, 0, 128, 255].repeat(160 * 90),
            );
            app.previews.frames.insert(
                11,
                Preview {
                    source: preview::Source::Normal,
                    list: handle.clone(),
                    layout: handle,
                    captured: true,
                    icon: None,
                },
            );
        }
        if name.ends_with("-pending") || name == "layout-hidden" {
            app.privacy_mode = if name == "layout-hidden" {
                PrivacyMode::Hidden
            } else {
                PrivacyMode::Glass
            };
            let _ = app.capture_previews();
        }
        // Check the very first redraw on a privacy switch, before new images arrive.
        let last_frame = if name.starts_with("list-") || name.starts_with("layout-") {
            0
        } else {
            8
        };
        for i in 0..=last_frame {
            let mut ui = UserInterface::build(app.view(), bounds.size(), cache, &mut renderer);
            let point = if name == "template-hover" {
                Point::new(380., if i % 2 == 0 { 320. } else { 353. })
            } else {
                Point::new(450., if i % 2 == 0 { 186. } else { 225. })
            };
            let cursor = mouse::Cursor::Available(point);
            let mut messages = Vec::new();
            let _ = ui.update(
                &[
                    iced::Event::Mouse(mouse::Event::CursorMoved { position: point }),
                    iced::Event::Window(iced::window::Event::RedrawRequested(
                        iced::time::Instant::now(),
                    )),
                ],
                cursor,
                &mut renderer,
                &mut clipboard::Null,
                &mut messages,
            );
            ui.draw(
                &mut renderer,
                &theme,
                &Style {
                    text_color: theme.palette().text,
                },
                cursor,
            );
            cache = ui.into_cache();
            let layers = renderer.layers();
            let dirty = damage::diff(
                &last,
                layers,
                |layer| vec![layer.bounds],
                iced_tiny_skia::Layer::damage,
            );
            if name == "layout-hidden" {
                assert!(
                    dirty
                        .iter()
                        .all(|rect| rect.width.is_finite() && rect.height.is_finite()),
                    "non-finite hidden title damage: {dirty:?}"
                );
            }
            let mut dirty = damage::group(dirty, bounds);
            if name == "row" && i > 0 {
                // A title, preview or overlapping overlay changes part of the row.
                dirty = vec![Rectangle {
                    x: 150.,
                    y: 88.,
                    width: 150.,
                    height: 75.,
                }];
            }
            last = layers.to_vec();
            renderer.draw(
                &mut buffer.as_mut(),
                &mut mask,
                &viewport,
                &dirty,
                theme.palette().background,
            );
            for message in messages {
                if matches!(
                    message,
                    Message::Menu(
                        _,
                        context_menu::Event::Menu(dropdown_menu::Event::Highlight(..))
                    )
                ) {
                    let _ = app.update(message);
                }
            }
            if name == "submenu" {
                let item = if i % 2 == 0 {
                    MenuItem::Command(Command::Center)
                } else {
                    MenuItem::Screens
                };
                let _ = app.menu.state.update(context_menu::Event::Menu(
                    dropdown_menu::Event::Highlight(item),
                ));
            }
            if i == last_frame || (i == 1 && name == "menu") {
                let clean = renderer.screenshot(size, 1., theme.palette().background);
                let mut actual = buffer.data().to_vec();
                for pixel in actual.chunks_exact_mut(4) {
                    pixel.swap(0, 2);
                }
                save(if i == 1 { "menu-start" } else { name }, size, &actual);
                if last_frame == 0 {
                    let has_raw = actual.chunks_exact(4).any(|p| p == [255, 0, 128, 255]);
                    assert_eq!(has_raw, name.ends_with("-clear"), "{name}");
                }
                let toolbar = &clean[..size.width as usize * 32 * 4];
                if let Some(previous) = &toolbar_pixels {
                    assert!(toolbar == previous, "toolbar obscured by {name}");
                } else {
                    toolbar_pixels = Some(toolbar.to_vec());
                }
                let count = actual
                    .chunks_exact(4)
                    .zip(clean.chunks_exact(4))
                    .filter(|(a, b)| a != b)
                    .count();
                if count != 0 {
                    mismatches.push((name, count));
                }
            }
        }
    }
    assert!(mismatches.is_empty(), "changed pixels: {mismatches:?}");
}

#[test]
fn template_menu_reopening_and_selection_changes_retire_previous_choices() {
    let mut app = scenario();
    open_templates(&mut app);
    let stale = Message::Menu(
        app.menu.generation,
        context_menu::Event::Menu(dropdown_menu::Event::Activate(MenuItem::Template(
            LayoutTemplate::LeftHalf,
        ))),
    );
    app.select_window(22, true);
    assert!(!app.menu.state.is_open());
    open_templates(&mut app);
    let _ = app.update(stale);
    assert!(app.menu.state.is_open());
    assert!(app.batch_preview().is_none());
    let _ = app.update(Message::ListPress(11));
    assert!(!app.menu.state.is_open());
}

#[test]
fn selection_does_not_shift_the_clicked_row() {
    let renderer = iced::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.));
    for width in [480., 600., 1080., 1440.] {
        let mut app = scenario();
        let mut heights = Vec::new();
        for selected in [None, Some(11)] {
            app.selected = selected;
            let mut view = app.view();
            let mut tree = Tree::new(view.as_widget());
            let node = view.as_widget_mut().layout(
                &mut tree,
                &renderer,
                &Limits::new(Size::ZERO, Size::new(width, 320.)),
            );
            heights.push(node.children()[0].size().height);
        }
        assert_eq!(heights[0], heights[1], "width {width}");
    }
}

#[derive(Default)]
struct SideScroll {
    offset: f32,
    limit: f32,
}

impl iced::advanced::widget::Operation for SideScroll {
    fn traverse(&mut self, visit: &mut dyn FnMut(&mut dyn iced::advanced::widget::Operation)) {
        visit(self);
    }
    fn scrollable(
        &mut self,
        _: Option<&iced::advanced::widget::Id>,
        bounds: iced::Rectangle,
        content: iced::Rectangle,
        translation: iced::Vector,
        _: &mut dyn iced::advanced::widget::operation::Scrollable,
    ) {
        if bounds.x > 220. && bounds.y < 250. && bounds.width <= 220. {
            self.offset = translation.y;
            self.limit = content.height - bounds.height;
        }
    }
}

fn wheel_in_side_panel(mode: ViewMode, settings: bool, size: Size, scale: f32) {
    let mut app = scenario();
    app.view.group.update(toggle_group::Event::Toggle(mode));
    app.settings = settings.then_some(view::Section::ForegroundHotKey);
    app.display_scale = scale;
    let mut renderer = iced::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.));
    let mut cache = Cache::default();
    for dy in [0., -96., -3000., -96., 120., 3000., 96.] {
        let mut ui = UserInterface::build(app.view(), size, cache, &mut renderer);
        let mut messages = Vec::new();
        let _ = ui.update(
            &[
                wheel(dy),
                iced::Event::Window(iced::window::Event::RedrawRequested(
                    iced::time::Instant::now(),
                )),
            ],
            mouse::Cursor::Available(Point::new(size.width - 95., size.height / 2.)),
            &mut renderer,
            &mut clipboard::Null,
            &mut messages,
        );
        let mut scroll = SideScroll::default();
        ui.operate(&renderer, &mut scroll);
        if settings
            && mode == ViewMode::Layout
            && dy == -3000.
            && std::env::var_os("WM_UI_SHOTS").is_some()
        {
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
            save(
                &format!("settings-bottom-{}", size.height),
                pixels,
                &renderer.screenshot(pixels, scale, theme.palette().background),
            );
        }
        cache = ui.into_cache();
        for msg in messages {
            match msg {
                Message::LayoutResized(size) => app.layout_viewport = size,
                Message::LayoutScroll(_) => panic!("wheel over sidebar reached canvas"),
                _ => {}
            }
        }
        assert!(scroll.limit > 120., "no sidebar scroll range in {mode:?}");
        match dy as i32 {
            -3000 => assert!((scroll.offset - scroll.limit).abs() < 1.),
            3000 | 96 => assert_eq!(scroll.offset, 0.),
            120 => assert!(scroll.offset > 0. && scroll.offset < scroll.limit),
            -96 => assert!(scroll.offset > 0.),
            _ => {}
        }
    }
}

#[test]
fn wheel_stays_over_actions_in_both_views() {
    wheel_in_side_panel(ViewMode::List, false, Size::new(960., 420.), 1.);
    wheel_in_side_panel(ViewMode::Layout, false, Size::new(960., 420.), 1.);
}

#[test]
fn settings_glass_blur_keeps_the_same_scroll_extent_in_all_languages() {
    let mut app = scenario();
    app.settings = Some(view::Section::ForegroundHotKey);
    app.privacy_mode = PrivacyMode::Glass;
    let mut renderer = iced::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.));
    for language in [Language::ZhCn, Language::ZhTw, Language::En] {
        app.language = language;
        let mut extent = None;
        let mut cache = Cache::default();
        for blur in 0..=100 {
            app.glass_blur = blur;
            app.show_cross_screen_drag_thumbnail = blur % 2 == 0;
            let mut ui =
                UserInterface::build(app.view(), Size::new(960., 540.), cache, &mut renderer);
            let mut scroll = SideScroll::default();
            ui.operate(&renderer, &mut scroll);
            assert!(scroll.limit > 0.);
            assert_eq!(
                *extent.get_or_insert(scroll.limit),
                scroll.limit,
                "{language:?} at {blur}"
            );
            cache = ui.into_cache();
        }
    }
}

#[test]
fn settings_scroll_to_the_last_control_in_both_views() {
    for mode in [ViewMode::List, ViewMode::Layout] {
        for (size, scale) in [
            (Size::new(480., 320.), 1.5),
            (Size::new(960., 420.), 1.25),
            (Size::new(1080., 720.), 1.),
        ] {
            wheel_in_side_panel(mode, true, size, scale);
        }
    }
}

#[test]
fn batch_templates_use_each_windows_own_screen() {
    let mut app = scenario();
    for win in &mut app.windows {
        win.rect = Rect {
            left: win.rect.left + 40,
            top: win.rect.top + 40,
            right: win.rect.left + 340,
            bottom: win.rect.top + 240,
        };
    }
    app.select_window(11, false);
    app.select_window(22, true);
    for template in menu::SINGLE_TEMPLATES {
        open_templates(&mut app);
        let _ = app.update(Message::Menu(
            app.menu.generation,
            context_menu::Event::Menu(dropdown_menu::Event::Activate(MenuItem::Template(template))),
        ));
        let preview = app.batch_preview().unwrap();
        assert_eq!(preview.kind, multi_select::BatchKind::Template(template));
        assert_eq!(preview.windows.len(), 2);
        assert!(preview.skipped.is_empty());
        for (planned, win) in preview.windows.iter().zip(&app.windows) {
            assert_eq!(planned.screen, win.screen);
            let area = crate::templates::work_area(&app.screens[win.screen]);
            assert!(
                planned.rect.left >= area.left
                    && planned.rect.top >= area.top
                    && planned.rect.right <= area.right
                    && planned.rect.bottom <= area.bottom
            );
            // A synthetic handle has no sizing frame, so it only moves.
            assert_eq!((planned.rect.width(), planned.rect.height()), (300, 200));
            let right = matches!(
                template,
                LayoutTemplate::RightHalf
                    | LayoutTemplate::QuadrantTopRight
                    | LayoutTemplate::QuadrantBottomRight
            );
            let bottom = matches!(
                template,
                LayoutTemplate::QuadrantBottomLeft | LayoutTemplate::QuadrantBottomRight
            );
            let half = matches!(
                template,
                LayoutTemplate::LeftHalf | LayoutTemplate::RightHalf
            );
            if template == LayoutTemplate::Center {
                assert_eq!(
                    planned.rect.left + planned.rect.right,
                    area.left + area.right
                );
                assert_eq!(
                    planned.rect.top + planned.rect.bottom,
                    area.top + area.bottom
                );
            } else {
                assert_eq!(
                    planned.rect.left,
                    if right { area.right - 300 } else { area.left }
                );
                let top = if half {
                    area.top + (area.height() - 200) / 2
                } else if bottom {
                    area.bottom - 200
                } else {
                    area.top
                };
                assert_eq!(planned.rect.top, top);
            }
            assert!(!planned.restores_maximized);
        }
        let _ = app.update(Message::CancelBatch);
    }
}

#[test]
fn ctrl_unselect_keeps_the_remaining_target_active() {
    let mut app = scenario();
    app.select_window(11, false);
    app.select_window(22, true);
    app.select_window(22, true);
    assert_eq!(app.selected, Some(11));
    app.select_window(11, true);
    assert_eq!(app.selected, None);
}

#[test]
fn privacy_and_pin_change_the_rendered_thumbnail_in_both_views() {
    for mode in [ViewMode::List, ViewMode::Layout] {
        let mut app = scenario();
        app.view.group.update(toggle_group::Event::Toggle(mode));
        let size = Size::new(980., 560.);
        let pinned = |rgba: &[u8]| {
            rgba.chunks_exact(4)
                .filter(|p| p[0] > 195 && p[1] < 85 && p[2] < 95)
                .count()
        };
        let mut renderer = iced::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.));
        let mut contents: UserInterface<Message, iced::Theme, iced::Renderer> =
            UserInterface::build(
                iced::widget::column![
                    iced::widget::text("TEST 123").size(48),
                    iced::widget::text("Private fixture 123456").size(18)
                ],
                Size::new(240., 136.),
                Cache::default(),
                &mut renderer,
            );
        contents.draw(
            &mut renderer,
            &iced::Theme::Light,
            &Style {
                text_color: iced::Color::BLACK,
            },
            mouse::Cursor::Unavailable,
        );
        let pixels = renderer.screenshot(Size::new(240, 136), 1., iced::Color::WHITE);
        let handle = iced::widget::image::Handle::from_rgba(240, 136, pixels);
        let sample = Preview {
            source: preview::Source::Normal,
            list: handle.clone(),
            layout: handle,
            captured: true,
            icon: None,
        };
        app.previews.frames.insert(11, sample.clone());
        let normal = draw(&app, size, 1., &format!("{mode:?}-normal"));
        app.windows[0].topmost = true;
        let pin = draw(&app, size, 1., &format!("{mode:?}-pinned"));
        app.privacy_mode = PrivacyMode::Hidden;
        let _ = app.capture_previews();
        let masked = draw(&app, size, 1., &format!("{mode:?}-private"));
        app.windows[0].topmost = false;
        let hidden = draw(&app, size, 1., &format!("{mode:?}-unpin"));
        assert!(normal != hidden, "{mode:?} unchanged private preview");
        // A pin should remain legible without covering the preview with a solid badge.
        for (on, off) in [(&pin, &normal), (&masked, &hidden)] {
            let red_pixels = pinned(on).saturating_sub(pinned(off));
            assert!(
                (10..=48).contains(&red_pixels),
                "{mode:?} pin covers {red_pixels} red pixels"
            );
        }
        app.privacy_mode = PrivacyMode::Normal;
        app.layout_viewport = size;
        let task = app.capture_previews();
        assert!(task.units() > 0);
        let generation = app.previews.generation;
        app.previews.accept(11, generation, sample);
        assert!(normal == draw(&app, size, 1., &format!("{mode:?}-restored")));
    }
}

pub(super) mod interaction;
mod localization;
mod previews;
