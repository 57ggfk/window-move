use super::*;
use crate::layout::{layout_scrollbar, SCROLLBAR_WIDTH};
use crate::theme::ScrollbarState;
use iced::widget::{scrollable, Space};
use iced::{Length, Size};

fn redraw_event() -> iced::Event {
    iced::Event::Window(iced::window::Event::RedrawRequested(
        iced::time::Instant::now(),
    ))
}

fn press_event(button: Button) -> iced::Event {
    iced::Event::Mouse(mouse::Event::ButtonPressed(button))
}

fn cases() -> [(Size, f32, &'static str); 4] {
    [
        (Size::new(760.0, 560.0), 1.0, "regular-100"),
        (Size::new(360.0, 320.0), 1.25, "narrow-125"),
        (Size::new(760.0, 560.0), 1.5, "regular-150"),
        (Size::new(360.0, 320.0), 2.0, "narrow-200"),
    ]
}

fn states() -> [(ScrollbarState, &'static str); 3] {
    [
        (ScrollbarState::Active, "active"),
        (ScrollbarState::Hovered, "hovered"),
        (ScrollbarState::Dragged, "dragged"),
    ]
}

fn rail_app(dark: bool, size: Size) -> App {
    let mut app = sample();
    app.apply_choices(
        LanguageMode::English,
        if dark {
            ThemeMode::Dark
        } else {
            ThemeMode::Light
        },
    );
    app.system_dark = dark;
    app.direction = LayoutDirection::Portrait;
    app.layout_scroll = 0;
    app.layout_viewport = size;
    app.windows[0].rect = Rect {
        left: 0,
        top: 0,
        right: 1100,
        bottom: 300,
    };
    assert!(app.layout_max_scroll() > 0);
    let card = crate::layout::layout_card_rect(&app.windows[0], &app.layout_geo().0);
    let bar = layout_scrollbar(size.width, size.height, 0, app.layout_max_scroll()).unwrap();
    assert!(card.contains((bar.track.x + bar.track.width / 2.0).floor() as i32, 40,));
    app
}

fn render_layout_rail(
    app: &App,
    size: Size,
    scale: f32,
    state: ScrollbarState,
) -> (Size<u32>, Vec<u8>) {
    let mut renderer = iced::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.0));
    let mut ui = UserInterface::build(app.layout_view(), size, Cache::default(), &mut renderer);
    let bar = layout_scrollbar(
        size.width,
        size.height,
        app.layout_scroll,
        app.layout_max_scroll(),
    )
    .unwrap();
    let rail = Point::new(bar.track.x + bar.track.width / 2.0, size.height / 2.0);
    let thumb = Point::new(rail.x, bar.thumb.y + (bar.thumb.height / 2.0).min(20.0));
    let (cursor, events) = match state {
        ScrollbarState::Active => (mouse::Cursor::Unavailable, vec![redraw_event()]),
        ScrollbarState::Hovered => (
            mouse::Cursor::Available(rail),
            vec![
                iced::Event::Mouse(mouse::Event::CursorMoved { position: rail }),
                redraw_event(),
            ],
        ),
        ScrollbarState::Dragged => (
            mouse::Cursor::Available(thumb),
            vec![press_event(Button::Left), redraw_event()],
        ),
    };
    let mut messages = Vec::new();
    let _ = ui.update(
        &events,
        cursor,
        &mut renderer,
        &mut clipboard::Null,
        &mut messages,
    );
    let theme = app.palette().iced_theme();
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
    (pixels, rgba)
}

fn render_sidebar_rail(
    theme: &iced::Theme,
    size: Size,
    scale: f32,
    state: ScrollbarState,
) -> (Size<u32>, Vec<u8>) {
    let content = Space::new().width(Length::Fill).height(size.height * 2.0);
    let view: iced::Element<'_, Message> = scrollable(content)
        .width(Length::Fill)
        .height(Length::Fill)
        .into();
    let mut renderer = iced::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.0));
    let mut ui = UserInterface::build(view, size, Cache::default(), &mut renderer);
    let rail = Point::new(size.width - 2.0, size.height / 2.0);
    let thumb = Point::new(size.width - 2.0, 40.0);
    let (cursor, events) = match state {
        ScrollbarState::Active => (mouse::Cursor::Unavailable, vec![redraw_event()]),
        ScrollbarState::Hovered => (
            mouse::Cursor::Available(rail),
            vec![
                iced::Event::Mouse(mouse::Event::CursorMoved { position: rail }),
                redraw_event(),
            ],
        ),
        ScrollbarState::Dragged => (
            mouse::Cursor::Available(thumb),
            vec![press_event(Button::Left), redraw_event()],
        ),
    };
    let mut messages = Vec::new();
    let _ = ui.update(
        &events,
        cursor,
        &mut renderer,
        &mut clipboard::Null,
        &mut messages,
    );
    ui.draw(
        &mut renderer,
        theme,
        &Style {
            text_color: theme.palette().text,
        },
        cursor,
    );
    let pixels = Size::new((size.width * scale) as u32, (size.height * scale) as u32);
    let rgba = renderer.screenshot(pixels, scale, theme.palette().background);
    (pixels, rgba)
}

fn pixel(rgba: &[u8], pixels: Size<u32>, scale: f32, x: f32, y: f32) -> [u8; 4] {
    let x = ((x * scale).floor() as u32).min(pixels.width - 1);
    let y = ((y * scale).floor() as u32).min(pixels.height - 1);
    let offset = ((y * pixels.width + x) * 4) as usize;
    rgba[offset..offset + 4].try_into().unwrap()
}

fn track_width_at(rgba: &[u8], pixels: Size<u32>, scale: f32, y: f32, expected: [u8; 4]) -> usize {
    let y = ((y * scale).floor() as u32).min(pixels.height - 1);
    (0..pixels.width)
        .rev()
        .take_while(|&x| {
            let offset = ((y * pixels.width + x) * 4) as usize;
            rgba[offset..offset + 4] == expected
        })
        .count()
}

#[test]
fn layout_scrollbar_matches_sidebar_rail_and_geometry_across_states_themes_and_scales() {
    for dark in [false, true] {
        let theme_name = if dark { "dark" } else { "light" };
        for (size, scale, case) in cases() {
            let app = rail_app(dark, size);
            let theme = app.palette().iced_theme();
            for (state, state_name) in states() {
                let (layout_pixels, layout) = render_layout_rail(&app, size, scale, state);
                let (sidebar_pixels, sidebar) = render_sidebar_rail(&theme, size, scale, state);
                assert_eq!(layout_pixels, sidebar_pixels);
                let label = format!("{theme_name} {case} {state_name}");
                let (track, thumb) = crate::theme::scrollbar_colors(&theme, state);
                let track = track.into_rgba8();
                let thumb = thumb.into_rgba8();
                let thumb_y = 40.0;
                let track_y = size.height - 20.0;

                let layout_thumb = pixel(&layout, layout_pixels, scale, size.width - 2.0, thumb_y);
                let layout_track = pixel(&layout, layout_pixels, scale, size.width - 2.0, track_y);
                let sidebar_thumb =
                    pixel(&sidebar, sidebar_pixels, scale, size.width - 2.0, thumb_y);
                let sidebar_track =
                    pixel(&sidebar, sidebar_pixels, scale, size.width - 2.0, track_y);
                assert_eq!(layout_thumb, thumb, "{label} thumb color");
                assert_eq!(layout_track, track, "{label} track color");
                assert_eq!(layout_thumb, sidebar_thumb, "{label} thumb vs sidebar");
                assert_eq!(layout_track, sidebar_track, "{label} track vs sidebar");

                let width = track_width_at(&layout, layout_pixels, scale, track_y, track);
                let expected = SCROLLBAR_WIDTH * scale;
                assert!(
                    width >= expected.floor() as usize - 2 && width <= expected.ceil() as usize + 1,
                    "{label}: rail width was {width} physical pixels, expected about {expected}"
                );
                let corner = [
                    layout[((layout_pixels.width - 1) * 4) as usize],
                    layout[((layout_pixels.width - 1) * 4 + 1) as usize],
                    layout[((layout_pixels.width - 1) * 4 + 2) as usize],
                    layout[((layout_pixels.width - 1) * 4 + 3) as usize],
                ];
                assert_ne!(corner, thumb, "{label}: rail corner was square");
                assert_ne!(corner, track, "{label}: rail corner was square");
            }
        }
    }
}

#[test]
#[ignore = "renders synthetic layout scrollbar fixtures with tiny-skia"]
fn render_layout_scrollbar_fixtures() {
    for dark in [false, true] {
        let theme_name = if dark { "dark" } else { "light" };
        for (size, scale, case) in cases() {
            let app = rail_app(dark, size);
            let theme = app.palette().iced_theme();
            for (state, state_name) in states() {
                let (pixels, rgba) = render_layout_rail(&app, size, scale, state);
                save(
                    &format!("layout-scrollbar-{theme_name}-{state_name}-{case}"),
                    pixels,
                    &rgba,
                );
                let (pixels, rgba) = render_sidebar_rail(&theme, size, scale, state);
                save(
                    &format!("sidebar-scrollbar-{theme_name}-{state_name}-{case}"),
                    pixels,
                    &rgba,
                );
            }
        }
    }
}
