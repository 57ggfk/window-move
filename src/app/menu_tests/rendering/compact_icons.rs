use super::*;
use crate::app::preview::{Preview, Source};
use crate::hidden::{HiddenPlacement, HiddenWindow};
use crate::i18n::Language;
use iced::advanced::renderer::{Headless, Style};
use iced::advanced::widget::{operation::Outcome, Id, Operation};
use iced_runtime::{user_interface::Cache, UserInterface};

#[derive(Clone, Copy, Debug)]
enum CompactState {
    Waiting,
    Failed,
    WithIcon,
    Minimized,
    Hidden,
    CachedNormal,
    CachedGlass,
}

#[derive(Clone, Copy, Debug)]
enum RowState {
    Waiting,
    Failed,
    Minimized,
    Hidden,
    Captured,
}

fn solid_handle(width: u32, height: u32, color: [u8; 4]) -> iced::widget::image::Handle {
    iced::widget::image::Handle::from_rgba(width, height, color.repeat((width * height) as usize))
}

fn captured_icon_preview(icon: Option<iced::widget::image::Handle>) -> Preview {
    let thumbnail = solid_handle(32, 32, [0, 255, 255, 255]);
    Preview {
        source: Source::Icon,
        list: thumbnail.clone(),
        layout: thumbnail,
        captured: true,
        icon,
    }
}

fn captured_normal_preview(width: u32, height: u32) -> Preview {
    let thumbnail = solid_handle(width, height, [0, 255, 255, 255]);
    Preview {
        source: Source::Normal,
        list: thumbnail.clone(),
        layout: thumbnail,
        captured: true,
        icon: None,
    }
}

fn cyan(pixel: [u8; 3]) -> bool {
    pixel[0] < 80 && pixel[1] > 200 && pixel[2] > 200
}

fn cyan_bounds(
    rgba: &[u8],
    size: Size<u32>,
    region: (u32, u32, u32, u32),
) -> Option<(u32, u32, u32, u32)> {
    color_bounds(rgba, size, region, cyan)
}

fn physical_region(mode: ThumbnailMode, scale: f32) -> (u32, u32, u32, u32) {
    let (left, top, width, height) = list_thumb_rect(mode);
    (
        (left as f32 * scale).floor() as u32,
        (top as f32 * scale).floor() as u32,
        ((left + width) as f32 * scale).ceil() as u32,
        ((top + height) as f32 * scale).ceil() as u32,
    )
}

fn placeholder_rgb(palette: crate::theme::ThemePalette) -> [[u8; 3]; 4] {
    let colors = crate::app::preview::placeholder_colors(palette);
    let convert = |color: iced::Color| {
        [
            (color.r * 255.0).round() as u8,
            (color.g * 255.0).round() as u8,
            (color.b * 255.0).round() as u8,
        ]
    };
    [
        convert(colors.surface),
        convert(colors.border),
        convert(colors.titlebar),
        convert(colors.skeleton),
    ]
}

fn placeholder_pixels(
    rgba: &[u8],
    size: Size<u32>,
    region: (u32, u32, u32, u32),
    colors: [[u8; 3]; 4],
) -> usize {
    let (x0, y0, x1, y1) = region;
    let mut count = 0;
    for y in y0.min(size.height)..y1.min(size.height) {
        for x in x0.min(size.width)..x1.min(size.width) {
            if colors.contains(&pixel_at(rgba, size, x, y)) {
                count += 1;
            }
        }
    }
    count
}

fn compact_app(
    dark: bool,
    scale: f32,
    state: CompactState,
    icon: &iced::widget::image::Handle,
) -> App {
    let mut app = placeholder_list_app(dark);
    app.thumb = ThumbnailMode::Compact;
    app.display_scale = scale;
    match state {
        CompactState::Waiting => {}
        CompactState::Failed => {
            app.previews.frames.insert(11, icon_preview(None));
        }
        CompactState::WithIcon => {
            app.previews
                .frames
                .insert(11, icon_preview(Some(icon.clone())));
        }
        CompactState::Minimized => {
            app.windows[0].state = WindowState::Minimized;
            app.previews
                .frames
                .insert(11, icon_preview(Some(icon.clone())));
        }
        CompactState::Hidden => {
            app.privacy_mode = PrivacyMode::Hidden;
            app.previews
                .frames
                .insert(11, icon_preview(Some(icon.clone())));
        }
        CompactState::CachedNormal => {
            app.privacy_mode = PrivacyMode::Normal;
            app.previews
                .frames
                .insert(11, captured_icon_preview(Some(icon.clone())));
        }
        CompactState::CachedGlass => {
            app.privacy_mode = PrivacyMode::Glass;
            app.previews
                .frames
                .insert(11, captured_icon_preview(Some(icon.clone())));
        }
    }
    app
}

fn row_app(
    dark: bool,
    scale: f32,
    mode: ThumbnailMode,
    state: RowState,
    icon: &iced::widget::image::Handle,
) -> App {
    let mut app = placeholder_list_app(dark);
    app.thumb = mode;
    app.display_scale = scale;
    let (width, height) = match mode {
        ThumbnailMode::Large => (120, 68),
        ThumbnailMode::Small => (80, 46),
        ThumbnailMode::Compact => (32, 32),
    };
    match state {
        RowState::Waiting => {}
        RowState::Failed => {
            app.previews
                .frames
                .insert(11, failed_preview(Some(icon.clone())));
        }
        RowState::Minimized => {
            app.windows[0].state = WindowState::Minimized;
            app.previews
                .frames
                .insert(11, icon_preview(Some(icon.clone())));
        }
        RowState::Hidden => {
            app.privacy_mode = PrivacyMode::Hidden;
            app.previews
                .frames
                .insert(11, icon_preview(Some(icon.clone())));
        }
        RowState::Captured => {
            app.previews
                .frames
                .insert(11, captured_normal_preview(width, height));
        }
    }
    app
}

fn assert_centered_bounds(
    bounds: (u32, u32, u32, u32),
    mode: ThumbnailMode,
    scale: f32,
    message: &str,
) {
    let (left, top, width, height) = list_thumb_rect(mode);
    let (center_x, center_y) = bounds_center(bounds);
    let expected_x = (left as f32 + width as f32 / 2.0) * scale;
    let expected_y = (top as f32 + height as f32 / 2.0) * scale;
    assert!(
        (center_x - expected_x).abs() <= 2.5 && (center_y - expected_y).abs() <= 2.5,
        "{message}: center ({center_x}, {center_y}) vs ({expected_x}, {expected_y})"
    );
}

#[test]
fn compact_rows_render_only_icons_across_states_themes_and_scales() {
    let icon = transparent_icon(32, 4, MAGENTA);
    let size = Size::new(900., 300.);
    for dark in [false, true] {
        for scale in [1.0, 1.25, 1.5, 2.0] {
            let pixels = Size::new((size.width * scale) as u32, (size.height * scale) as u32);
            let region = physical_region(ThumbnailMode::Compact, scale);
            for state in [
                CompactState::Waiting,
                CompactState::Failed,
                CompactState::WithIcon,
                CompactState::Minimized,
                CompactState::Hidden,
                CompactState::CachedNormal,
                CompactState::CachedGlass,
            ] {
                let app = compact_app(dark, scale, state, &icon);
                let rgba = draw(
                    &app,
                    size,
                    scale,
                    &format!("compact-icon-only-{dark}-{scale}-{state:?}"),
                );
                assert_eq!(
                    placeholder_pixels(&rgba, pixels, region, placeholder_rgb(app.palette())),
                    0,
                    "dark={dark} scale={scale} {state:?}: compact row painted a window placeholder"
                );
                assert!(
                    cyan_bounds(&rgba, pixels, region).is_none(),
                    "dark={dark} scale={scale} {state:?}: compact row painted a thumbnail"
                );
                match state {
                    CompactState::Waiting | CompactState::Failed => {
                        let bounds =
                            fallback_blue_bounds(&rgba, pixels, region).unwrap_or_else(|| {
                                panic!(
                                    "dark={dark} scale={scale} {state:?}: missing vector fallback"
                                )
                            });
                        let (width, height) = bounds_size(bounds);
                        let cap = (32.0 * scale).ceil() as u32 + 1;
                        assert!(
                            width <= cap && height <= cap,
                            "dark={dark} scale={scale} {state:?}: fallback {width}x{height} > {cap}"
                        );
                        assert_centered_bounds(
                            bounds,
                            ThumbnailMode::Compact,
                            scale,
                            &format!("dark={dark} scale={scale} {state:?}"),
                        );
                    }
                    _ => {
                        let bounds = magenta_bounds(&rgba, pixels, region).unwrap_or_else(|| {
                            panic!("dark={dark} scale={scale} {state:?}: missing application icon")
                        });
                        let (width, height) = bounds_size(bounds);
                        let visible = 24u32;
                        assert!(
                            (visible - 1..=visible + 1).contains(&width)
                                && (visible - 1..=visible + 1).contains(&height),
                            "dark={dark} scale={scale} {state:?}: 32px source icon {width}x{height}, expected {visible}x{visible} native pixels"
                        );
                        assert_centered_bounds(
                            bounds,
                            ThumbnailMode::Compact,
                            scale,
                            &format!("dark={dark} scale={scale} {state:?}"),
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn non_compact_rows_keep_placeholders_and_captured_thumbnails() {
    let icon = transparent_icon(32, 4, MAGENTA);
    let size = Size::new(900., 300.);
    for dark in [false, true] {
        for scale in [1.0, 2.0] {
            let pixels = Size::new((size.width * scale) as u32, (size.height * scale) as u32);
            for mode in [ThumbnailMode::Large, ThumbnailMode::Small] {
                let region = physical_region(mode, scale);
                for state in [
                    RowState::Waiting,
                    RowState::Failed,
                    RowState::Minimized,
                    RowState::Hidden,
                    RowState::Captured,
                ] {
                    let app = row_app(dark, scale, mode, state, &icon);
                    let rgba = draw(
                        &app,
                        size,
                        scale,
                        &format!("non-compact-{mode:?}-{dark}-{scale}-{state:?}"),
                    );
                    match state {
                        RowState::Captured => {
                            let bounds = cyan_bounds(&rgba, pixels, region)
                                .unwrap_or_else(|| panic!("{mode:?}: missing captured thumbnail"));
                            let (width, _) = bounds_size(bounds);
                            let (_, _, thumb_width, _) = list_thumb_rect(mode);
                            assert!(
                                width + 2 >= (thumb_width as f32 * scale) as u32,
                                "dark={dark} scale={scale} {mode:?}: captured thumbnail narrowed to {width}"
                            );
                        }
                        _ => {
                            assert!(
                                placeholder_pixels(
                                    &rgba,
                                    pixels,
                                    region,
                                    placeholder_rgb(app.palette())
                                ) > 0,
                                "dark={dark} scale={scale} {mode:?} {state:?}: placeholder surface missing"
                            );
                            match state {
                                RowState::Waiting => {
                                    let bounds = fallback_blue_bounds(&rgba, pixels, region)
                                        .unwrap_or_else(|| {
                                            panic!("{mode:?}: missing vector fallback")
                                        });
                                    assert_centered_bounds(
                                        bounds,
                                        mode,
                                        scale,
                                        &format!("{mode:?} {state:?}"),
                                    );
                                }
                                _ => {
                                    let bounds = magenta_bounds(&rgba, pixels, region)
                                        .unwrap_or_else(|| panic!("{mode:?}: missing icon"));
                                    if matches!(state, RowState::Hidden) {
                                        let (left, top, width, height) = list_thumb_rect(mode);
                                        let expected_x = (left as f32 + width as f32 / 2.0) * scale;
                                        let expected_y = (top as f32 + height as f32 / 2.0) * scale;
                                        let (center_x, center_y) = bounds_center(bounds);
                                        assert!(
                                            (center_x - expected_x).abs() <= 2.5,
                                            "{mode:?} Hidden: icon center x {center_x} vs {expected_x}"
                                        );
                                        assert!(
                                            center_y + 2.5 < expected_y,
                                            "{mode:?} Hidden: icon center y {center_y} should sit above {expected_y} for the title"
                                        );
                                    } else {
                                        assert_centered_bounds(
                                            bounds,
                                            mode,
                                            scale,
                                            &format!("{mode:?} {state:?}"),
                                        );
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn compact_rows_keep_three_language_rendering_and_icon_only_layout() {
    let icon = transparent_icon(32, 4, MAGENTA);
    let size = Size::new(900., 300.);
    let scale = 1.5;
    let pixels = Size::new((size.width * scale) as u32, (size.height * scale) as u32);
    let region = physical_region(ThumbnailMode::Compact, scale);
    for dark in [false, true] {
        let mut outputs = Vec::new();
        for (mode, language) in [
            (LanguageMode::SimplifiedChinese, Language::ZhCn),
            (LanguageMode::TraditionalChinese, Language::ZhTw),
            (LanguageMode::English, Language::En),
        ] {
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
            app.thumb = ThumbnailMode::Compact;
            app.display_scale = scale;
            app.windows[0].title = "Quarterly report — 合成紧凑夹具".into();
            app.windows[0].program = "fixture-editor.exe".into();
            app.previews
                .frames
                .insert(11, icon_preview(Some(icon.clone())));
            let rgba = draw(
                &app,
                size,
                scale,
                &format!("compact-language-{language:?}-{dark}"),
            );
            assert_eq!(
                placeholder_pixels(&rgba, pixels, region, placeholder_rgb(app.palette())),
                0,
                "{language:?} dark={dark}: compact row painted a placeholder"
            );
            assert!(
                cyan_bounds(&rgba, pixels, region).is_none(),
                "{language:?}: compact row painted a thumbnail"
            );
            assert!(
                magenta_bounds(&rgba, pixels, region).is_some(),
                "{language:?}: compact application icon missing"
            );
            outputs.push((language, rgba));
        }
        for index in 0..outputs.len() {
            for other in index + 1..outputs.len() {
                assert_ne!(
                    outputs[index].1, outputs[other].1,
                    "dark={dark}: {:?} and {:?} rendered identically",
                    outputs[index].0, outputs[other].0
                );
            }
        }
    }
}

fn render_strip(app: &App, strip: &crate::layout::strip::Strip, scale: f32) -> Vec<u8> {
    let mut strip = strip.clone();
    strip.bounds.left = 0;
    strip.bounds.top = 0;
    let width = strip.bounds.width() as f32;
    let height = crate::layout::strip::HEIGHT as f32;
    let mut renderer = iced::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.));
    let mut ui: UserInterface<Message, iced::Theme, iced::Renderer> = UserInterface::build(
        app.strip_view(&strip),
        Size::new(width, height),
        Cache::default(),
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
    let pixels = Size::new((width * scale) as u32, (height * scale) as u32);
    renderer.screenshot(pixels, scale, app.palette().screen_bg)
}

fn minimized_strip_app(dark: bool, thumb: ThumbnailMode, with_icon: bool) -> App {
    let mut app = placeholder_list_app(dark);
    app.thumb = thumb;
    app.windows[0].state = WindowState::Minimized;
    app.view
        .group
        .update(toggle_group::Event::Toggle(ViewMode::Layout));
    app.layout_viewport = Size::new(900., 560.);
    if with_icon {
        app.previews
            .frames
            .insert(11, icon_preview(Some(transparent_icon(32, 4, MAGENTA))));
    }
    app
}

pub(super) fn container_bounds(app: &App, size: Size, id: &str) -> iced::Rectangle {
    struct Bounds {
        target: Id,
        value: Option<iced::Rectangle>,
    }
    impl<T: Send + 'static> Operation<T> for Bounds {
        fn traverse(&mut self, visit: &mut dyn FnMut(&mut dyn Operation<T>)) {
            visit(self);
        }

        fn container(&mut self, id: Option<&Id>, bounds: iced::Rectangle) {
            if id == Some(&self.target) {
                self.value = Some(bounds);
            }
        }

        fn finish(&self) -> Outcome<T> {
            Outcome::None
        }
    }
    let mut renderer = iced::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.));
    let mut ui: UserInterface<Message, iced::Theme, iced::Renderer> =
        UserInterface::build(app.view(), size, Cache::default(), &mut renderer);
    let mut operation = Bounds {
        target: Id::from(id.to_owned()),
        value: None,
    };
    ui.operate(&renderer, &mut operation);
    operation
        .value
        .unwrap_or_else(|| panic!("missing container {id}"))
}

fn hidden_panel_app(dark: bool, thumb: ThumbnailMode) -> App {
    let mut app = scenario();
    app.windows.truncate(1);
    app.windows[0].title = "Fixture 11".into();
    app.windows[0].program = "fixture.exe".into();
    app.thumb = thumb;
    app.apply_choices(
        LanguageMode::English,
        if dark {
            ThemeMode::Dark
        } else {
            ThemeMode::Light
        },
    );
    app.system_dark = dark;
    app.hidden_panel = true;
    app.hidden
        .insert(HiddenWindow::from_capture(
            0x1001,
            401,
            "Secret title".into(),
            "fixture.exe".into(),
            0,
            1,
            Rect {
                left: 120,
                top: 80,
                right: 720,
                bottom: 520,
            },
            HiddenPlacement::default(),
            WindowState::Normal,
            false,
        ))
        .unwrap();
    app
}

fn region_equal(left: &[u8], right: &[u8], size: Size<u32>, region: iced::Rectangle) -> bool {
    let x0 = region.x.max(0.0) as u32;
    let y0 = region.y.max(0.0) as u32;
    let x1 = (region.x + region.width).min(size.width as f32) as u32;
    let y1 = (region.y + region.height).min(size.height as f32) as u32;
    for y in y0..y1 {
        for x in x0..x1 {
            let offset = ((y * size.width + x) * 4) as usize;
            if left[offset..offset + 4] != right[offset..offset + 4] {
                return false;
            }
        }
    }
    true
}

#[test]
fn compact_mode_does_not_change_minimized_strip_or_hidden_panel() {
    for dark in [false, true] {
        for with_icon in [false, true] {
            let large = minimized_strip_app(dark, ThumbnailMode::Large, with_icon);
            let compact = minimized_strip_app(dark, ThumbnailMode::Compact, with_icon);
            let strip = large.layout_strips().into_iter().next().unwrap();
            assert_eq!(
                render_strip(&large, &strip, 1.5),
                render_strip(&compact, &strip, 1.5),
                "dark={dark} with_icon={with_icon}: compact mode changed the minimized strip"
            );
        }

        let size = Size::new(900., 560.);
        let pixels = Size::new(900, 560);
        let large = hidden_panel_app(dark, ThumbnailMode::Large);
        let compact = hidden_panel_app(dark, ThumbnailMode::Compact);
        let panel = container_bounds(&large, size, "hidden-panel");
        let large_rgba = draw(&large, size, 1., &format!("hidden-panel-large-{dark}"));
        let compact_rgba = draw(&compact, size, 1., &format!("hidden-panel-compact-{dark}"));
        assert!(
            region_equal(&large_rgba, &compact_rgba, pixels, panel),
            "dark={dark}: compact mode changed the hidden panel"
        );
    }
}

#[test]
#[ignore = "renders synthetic compact icon-only fixtures with tiny-skia"]
fn render_compact_icon_only_fixtures() {
    let icon = fixture_icon(32);
    let size = Size::new(900., 300.);
    for dark in [false, true] {
        for scale in [1.0, 1.25, 1.5, 2.0] {
            for state in [
                CompactState::Waiting,
                CompactState::Failed,
                CompactState::WithIcon,
                CompactState::Minimized,
                CompactState::Hidden,
                CompactState::CachedNormal,
                CompactState::CachedGlass,
            ] {
                let app = compact_app(dark, scale, state, &icon);
                draw(
                    &app,
                    size,
                    scale,
                    &format!("compact-fixture-{dark}-{scale}-{state:?}"),
                );
            }
        }
    }
    for (mode, language) in [
        (LanguageMode::SimplifiedChinese, "zhcn"),
        (LanguageMode::TraditionalChinese, "zhtw"),
        (LanguageMode::English, "en"),
    ] {
        for dark in [false, true] {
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
            app.thumb = ThumbnailMode::Compact;
            app.display_scale = 1.5;
            app.windows[0].title = "Quarterly report — 合成紧凑夹具".into();
            app.windows[0].program = "fixture-editor.exe".into();
            app.previews
                .frames
                .insert(11, icon_preview(Some(icon.clone())));
            draw(
                &app,
                size,
                1.5,
                &format!("compact-fixture-language-{language}-{dark}"),
            );
        }
    }
}
