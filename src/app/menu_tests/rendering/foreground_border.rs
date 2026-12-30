use super::*;
use crate::app::menu_tests::layout_menu::send_messages;
use crate::app::preview::{Preview, Source};
use crate::model::{Rect, WindowState, WindowTarget};
use iced::advanced::renderer::{Headless, Style};
use iced::mouse::{Button, Event::ButtonPressed};
use iced::Rectangle;
use iced_runtime::{user_interface::Cache, UserInterface};

fn foreground_app(dark: bool) -> App {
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
    app.view
        .group
        .update(toggle_group::Event::Toggle(ViewMode::Layout));
    app
}

fn add_solid_card(app: &mut App, hwnd: usize, pid: u32, rect: Rect, color: [u8; 4], topmost: bool) {
    app.windows.push(WindowInfo {
        hwnd,
        pid,
        title: format!("Card {hwnd}"),
        program: "fixture.exe".into(),
        screen: 0,
        rect,
        state: WindowState::Normal,
        topmost,
    });
    let width = rect.width().max(1) as u32;
    let height = rect.height().max(1) as u32;
    let handle = iced::widget::image::Handle::from_rgba(
        width,
        height,
        color.repeat((width * height) as usize),
    );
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

fn two_cards(dark: bool) -> App {
    let mut app = foreground_app(dark);
    add_solid_card(
        &mut app,
        1,
        101,
        Rect {
            left: 20,
            top: 20,
            right: 320,
            bottom: 300,
        },
        [200, 20, 30, 255],
        false,
    );
    add_solid_card(
        &mut app,
        2,
        202,
        Rect {
            left: 100,
            top: 20,
            right: 420,
            bottom: 300,
        },
        [30, 180, 40, 255],
        false,
    );
    app.z_order = vec![app.windows[1].target(), app.windows[0].target()];
    app.selected = Some(1);
    app
}

fn card_rect(app: &App, hwnd: usize) -> Rect {
    let geometry = app.layout_geo().0;
    let win = app.windows.iter().find(|win| win.hwnd == hwnd).unwrap();
    crate::layout::layout_card_rect(win, &geometry)
}

fn render_layout(app: &App, size: Size, scale: f32, cache: &mut Cache) -> (Size<u32>, Vec<u8>) {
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

fn pixel(rgba: &[u8], pixels: Size<u32>, x: f32, y: f32, scale: f32) -> [u8; 4] {
    let x = ((x * scale).floor() as u32).min(pixels.width - 1);
    let y = ((y * scale).floor() as u32).min(pixels.height - 1);
    let offset = ((y * pixels.width + x) * 4) as usize;
    rgba[offset..offset + 4].try_into().unwrap()
}

fn assert_edge(
    rgba: &[u8],
    pixels: Size<u32>,
    scale: f32,
    start: f32,
    end: f32,
    fixed: f32,
    horizontal: bool,
    expected: [u8; 4],
) {
    let mut value = start;
    while value <= end {
        let (x, y) = if horizontal {
            (value, fixed)
        } else {
            (fixed, value)
        };
        assert_eq!(
            pixel(rgba, pixels, x, y, scale),
            expected,
            "edge pixel at ({x}, {y}) scale {scale}"
        );
        value += 1.0;
    }
}

#[test]
fn foreground_selected_border_is_complete_over_overlapping_images() {
    for dark in [false, true] {
        for scale in [1.0, 1.5, 2.0] {
            let mut app = two_cards(dark);
            let selected = app.windows[0].target();
            app.foreground = Some(selected);
            let size = app.layout_viewport;
            let mut cache = Cache::default();
            let (pixels, rgba) = render_layout(&app, size, scale, &mut cache);
            let selected_card = card_rect(&app, selected.hwnd);
            let front_card = card_rect(&app, 2);
            let border = app.palette().selected_border.into_rgba8();

            // The front image overlaps the top, bottom and right edges of the
            // selected card. All four inner edges must remain continuous.
            assert_edge(
                &rgba,
                pixels,
                scale,
                selected_card.left as f32 + 2.0,
                selected_card.right as f32 - 2.0,
                selected_card.top as f32 + 1.0,
                true,
                border,
            );
            assert_edge(
                &rgba,
                pixels,
                scale,
                selected_card.left as f32 + 2.0,
                selected_card.right as f32 - 2.0,
                selected_card.bottom as f32 - 1.0,
                true,
                border,
            );
            assert_edge(
                &rgba,
                pixels,
                scale,
                selected_card.top as f32 + 2.0,
                selected_card.bottom as f32 - 2.0,
                selected_card.left as f32 + 1.0,
                false,
                border,
            );
            assert_edge(
                &rgba,
                pixels,
                scale,
                selected_card.top as f32 + 2.0,
                selected_card.bottom as f32 - 2.0,
                selected_card.right as f32 - 1.0,
                false,
                border,
            );

            assert_eq!(
                pixel(
                    &rgba,
                    pixels,
                    selected_card.left as f32 + 10.0,
                    selected_card.top as f32 + 50.0,
                    scale
                ),
                [200, 20, 30, 255]
            );
            assert_eq!(
                pixel(
                    &rgba,
                    pixels,
                    front_card.left as f32 + 20.0,
                    selected_card.top as f32 + 80.0,
                    scale
                ),
                [30, 180, 40, 255]
            );

            let overlap = Point::new(
                front_card.left as f32 + 20.0,
                selected_card.top as f32 + 80.0,
            );
            let bounds = Rectangle::with_size(size);
            assert_eq!(
                app.layout_canvas().hit(overlap.x, overlap.y, bounds),
                Some(2)
            );
            let mut input_cache = Cache::default();
            send_messages(
                &mut app,
                &mut input_cache,
                overlap,
                &[iced::Event::Mouse(ButtonPressed(Button::Left))],
            );
            assert_eq!(app.drag.as_ref().unwrap().hwnd, 2);
            let _ = app.update(Message::DragEnd);
        }
    }
}

#[test]
fn foreground_changes_redraw_and_require_the_same_window_identity() {
    let mut app = two_cards(false);
    let selected = app.windows[0].target();
    let front = app.windows[1].target();
    let selected_card = card_rect(&app, selected.hwnd);
    let size = app.layout_viewport;
    let sample = Point::new(selected_card.right as f32 - 1.0, 150.0);
    let mut cache = Cache::default();

    let (pixels, baseline) = render_layout(&app, size, 1.0, &mut cache);
    assert_eq!(
        pixel(&baseline, pixels, sample.x, sample.y, 1.0),
        [30, 180, 40, 255]
    );

    app.foreground = Some(selected);
    let (pixels, selected_rgba) = render_layout(&app, size, 1.0, &mut cache);
    assert_eq!(
        pixel(&selected_rgba, pixels, sample.x, sample.y, 1.0),
        app.palette().selected_border.into_rgba8()
    );

    app.foreground = Some(front);
    let (pixels, other_rgba) = render_layout(&app, size, 1.0, &mut cache);
    assert_eq!(
        pixel(&other_rgba, pixels, sample.x, sample.y, 1.0),
        [30, 180, 40, 255]
    );

    let replacement = WindowTarget {
        hwnd: selected.hwnd,
        pid: selected.pid + 1,
    };
    app.foreground = Some(replacement);
    let (pixels, replaced_rgba) = render_layout(&app, size, 1.0, &mut cache);
    assert_eq!(
        pixel(&replaced_rgba, pixels, sample.x, sample.y, 1.0),
        [30, 180, 40, 255]
    );

    app.windows[0].pid = replacement.pid;
    app.foreground = Some(replacement);
    let (pixels, matched_rgba) = render_layout(&app, size, 1.0, &mut cache);
    assert_eq!(
        pixel(&matched_rgba, pixels, sample.x, sample.y, 1.0),
        app.palette().selected_border.into_rgba8()
    );

    let generation = app.previews.generation;
    let requests = app.previews.requests.len();
    let prints = crate::win32::PRINTS.get();
    let _ = app.update(Message::ForegroundChanged(Some(selected)));
    assert_eq!(app.foreground, Some(selected));
    assert_eq!(app.previews.generation, generation);
    assert_eq!(app.previews.requests.len(), requests);
    assert_eq!(crate::win32::PRINTS.get(), prints);
}

#[test]
fn foreground_border_requires_primary_single_visible_selection() {
    let mut app = two_cards(false);
    let selected = app.windows[0].target();
    let front = app.windows[1].target();
    let selected_card = card_rect(&app, selected.hwnd);
    let size = app.layout_viewport;
    let sample = Point::new(selected_card.right as f32 - 1.0, 150.0);
    let border = app.palette().selected_border.into_rgba8();
    let mut cache = Cache::default();
    let render_sample = |app: &App, cache: &mut Cache| {
        let (pixels, rgba) = render_layout(app, size, 1.0, cache);
        pixel(&rgba, pixels, sample.x, sample.y, 1.0)
    };

    app.foreground = Some(selected);
    assert_eq!(render_sample(&app, &mut cache), border);

    app.foreground = Some(WindowTarget { hwnd: 999, pid: 9 });
    assert_ne!(render_sample(&app, &mut cache), border);

    app.windows[0].topmost = true;
    app.foreground = Some(front);
    assert_ne!(render_sample(&app, &mut cache), border);
    app.manager_topmost = true;
    assert_ne!(render_sample(&app, &mut cache), border);
    app.foreground = Some(selected);
    assert_eq!(render_sample(&app, &mut cache), border);
    app.manager_topmost = false;

    app.query = "no-match".into();
    assert_eq!(render_sample(&app, &mut cache), border);
    app.query.clear();

    app.select_window(front.hwnd, false);
    app.select_window(selected.hwnd, true);
    assert_eq!(app.selected, Some(selected.hwnd));
    app.foreground = Some(selected);
    assert_ne!(render_sample(&app, &mut cache), border);

    app.select_window(selected.hwnd, false);
    app.foreground = Some(selected);
    assert_eq!(render_sample(&app, &mut cache), border);

    app.windows[0].state = WindowState::Minimized;
    assert_ne!(render_sample(&app, &mut cache), border);
}

#[test]
fn dragged_foreground_selection_keeps_drag_border_priority() {
    let mut app = two_cards(false);
    let selected = app.windows[0].target();
    let selected_card = card_rect(&app, selected.hwnd);
    let size = app.layout_viewport;
    app.foreground = Some(selected);
    app.drag_start(selected.hwnd, 60.0, 80.0, size);
    app.drag.as_mut().unwrap().moved = true;
    let mut cache = Cache::default();
    let (pixels, rgba) = render_layout(&app, size, 1.0, &mut cache);
    assert_eq!(
        pixel(&rgba, pixels, selected_card.right as f32 - 1.0, 150.0, 1.0),
        app.palette().drag_border.into_rgba8()
    );
}

#[test]
fn foreground_border_stays_below_the_minimized_strip() {
    let mut app = foreground_app(false);
    add_solid_card(
        &mut app,
        1,
        101,
        Rect {
            left: 20,
            top: 20,
            right: 300,
            bottom: 520,
        },
        [200, 20, 30, 255],
        false,
    );
    add_solid_card(
        &mut app,
        2,
        202,
        Rect {
            left: 0,
            top: 20,
            right: 400,
            bottom: 200,
        },
        [30, 180, 40, 255],
        false,
    );
    add_solid_card(
        &mut app,
        3,
        303,
        Rect {
            left: 20,
            top: 20,
            right: 120,
            bottom: 120,
        },
        [40, 40, 40, 255],
        false,
    );
    app.windows[2].state = WindowState::Minimized;
    app.z_order = vec![
        app.windows[1].target(),
        app.windows[0].target(),
        app.windows[2].target(),
    ];
    app.selected = Some(1);
    app.foreground = Some(app.windows[0].target());
    let size = app.layout_viewport;
    let selected_card = card_rect(&app, 1);
    let strip = app.layout_strips()[0].bounds;
    let strip_point = Point::new(selected_card.left as f32 + 1.0, strip.top as f32 + 5.0);
    let overlap_point = Point::new(selected_card.left as f32 + 1.0, 100.0);
    let mut cache = Cache::default();

    app.foreground = None;
    let (pixels, baseline) = render_layout(&app, size, 1.0, &mut cache);
    let baseline_strip = pixel(&baseline, pixels, strip_point.x, strip_point.y, 1.0);
    assert_eq!(
        pixel(&baseline, pixels, overlap_point.x, overlap_point.y, 1.0),
        [30, 180, 40, 255]
    );

    app.foreground = Some(app.windows[0].target());
    let (pixels, rgba) = render_layout(&app, size, 1.0, &mut cache);
    assert_eq!(
        pixel(&rgba, pixels, overlap_point.x, overlap_point.y, 1.0),
        app.palette().selected_border.into_rgba8()
    );
    assert_eq!(
        pixel(&rgba, pixels, strip_point.x, strip_point.y, 1.0),
        baseline_strip
    );
    assert_ne!(
        pixel(&rgba, pixels, strip_point.x, strip_point.y, 1.0),
        app.palette().selected_border.into_rgba8()
    );
}

#[test]
fn maximized_foreground_border_is_inset_inside_the_clamped_card() {
    let mut app = foreground_app(false);
    let baseline_app = foreground_app(false);
    let size = app.layout_viewport;
    let mut cache = Cache::default();
    let (pixels, baseline) = render_layout(&baseline_app, size, 1.0, &mut cache);
    add_solid_card(
        &mut app,
        1,
        101,
        Rect {
            left: -8,
            top: -8,
            right: 608,
            bottom: 408,
        },
        [200, 20, 30, 255],
        false,
    );
    app.windows[0].state = WindowState::Maximized;
    app.selected = Some(1);
    app.foreground = Some(app.windows[0].target());
    let card = card_rect(&app, 1);
    assert_eq!(
        card,
        Rect {
            left: 20,
            top: 20,
            right: 620,
            bottom: 420
        }
    );
    let (_, rgba) = render_layout(&app, size, 1.0, &mut cache);
    let border = app.palette().selected_border.into_rgba8();
    let mid_x = ((card.left + card.right) as f32 * 0.5).floor();
    let mid_y = ((card.top + card.bottom) as f32 * 0.5).floor();
    for (x, y) in [
        (mid_x, card.top as f32 + 1.0),
        (mid_x, card.bottom as f32 - 1.0),
        (card.left as f32 + 1.0, mid_y),
        (card.right as f32 - 1.0, mid_y),
    ] {
        assert_eq!(pixel(&rgba, pixels, x, y, 1.0), border);
    }
    assert_eq!(
        pixel(&rgba, pixels, card.left as f32 - 1.0, mid_y, 1.0),
        pixel(&baseline, pixels, card.left as f32 - 1.0, mid_y, 1.0)
    );
    assert_eq!(
        pixel(&rgba, pixels, mid_x, card.top as f32 - 1.0, 1.0),
        pixel(&baseline, pixels, mid_x, card.top as f32 - 1.0, 1.0)
    );
}
