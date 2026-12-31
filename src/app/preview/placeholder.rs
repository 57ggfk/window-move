use crate::theme::ThemePalette;
use iced::advanced::text::{Alignment, LineHeight, Paragraph, Shaping, Wrapping};
use iced::widget::{canvas, image, svg};
use iced::{Color, Point, Rectangle, Size};

pub(in crate::app) fn fallback_icon() -> &'static svg::Handle {
    static ICON: std::sync::OnceLock<svg::Handle> = std::sync::OnceLock::new();
    const ICON_SVG: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32">
      <defs>
        <linearGradient id="tile" x1="3" y1="2" x2="29" y2="30" gradientUnits="userSpaceOnUse">
          <stop offset="0" stop-color="#5a9bf7"/>
          <stop offset="1" stop-color="#2f6fd0"/>
        </linearGradient>
      </defs>
      <rect x="1.5" y="1.5" width="29" height="29" rx="7.5" fill="url(#tile)" stroke="#245ba8" stroke-width="1"/>
      <rect x="6.5" y="8" width="19" height="16" rx="2.4" fill="#ffffff" fill-opacity="0.95"/>
      <path d="M6.5 12.4h19" stroke="#9ab8e5" stroke-width="1.25"/>
      <rect x="9" y="15.5" width="10.5" height="2" rx="1" fill="#82a5d7"/>
      <rect x="9" y="19.2" width="6.5" height="2" rx="1" fill="#b2c8e7"/>
    </svg>"##;
    ICON.get_or_init(|| svg::Handle::from_memory(ICON_SVG))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::app) enum IconPlacement {
    Centered { edge: f32 },
    TopLeft { edge: f32, inset: f32, top: f32 },
}

impl IconPlacement {
    pub(in crate::app) fn edge(self) -> f32 {
        match self {
            Self::Centered { edge } | Self::TopLeft { edge, .. } => edge,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::app) struct PlaceholderColors {
    pub(in crate::app) surface: Color,
    pub(in crate::app) border: Color,
    pub(in crate::app) titlebar: Color,
    pub(in crate::app) skeleton: Color,
    pub(in crate::app) text: Color,
}

impl PlaceholderColors {
    fn with_opacity(self, opacity: f32) -> Self {
        let opacity = opacity.clamp(0.0, 1.0);
        let apply = |color: Color| Color {
            a: color.a * opacity,
            ..color
        };
        Self {
            surface: apply(self.surface),
            border: apply(self.border),
            titlebar: apply(self.titlebar),
            skeleton: apply(self.skeleton),
            text: apply(self.text),
        }
    }
}

fn mix(left: Color, right: Color, amount: f32) -> Color {
    let amount = amount.clamp(0.0, 1.0);
    Color::from_rgba(
        left.r + (right.r - left.r) * amount,
        left.g + (right.g - left.g) * amount,
        left.b + (right.b - left.b) * amount,
        left.a + (right.a - left.a) * amount,
    )
}

pub(in crate::app) fn over(background: Color, foreground: Color) -> Color {
    let alpha = foreground.a.clamp(0.0, 1.0);
    Color::from_rgba(
        foreground.r * alpha + background.r * (1.0 - alpha),
        foreground.g * alpha + background.g * (1.0 - alpha),
        foreground.b * alpha + background.b * (1.0 - alpha),
        1.0,
    )
}

pub(in crate::app) fn placeholder_colors(palette: ThemePalette) -> PlaceholderColors {
    let surface = over(palette.screen_bg, palette.card_bg);
    let border = mix(surface, palette.card_border, 0.58);
    PlaceholderColors {
        surface,
        border,
        titlebar: mix(surface, palette.card_border, 0.18),
        skeleton: mix(surface, palette.card_border, 0.29),
        text: palette.screen_label,
    }
}

pub(in crate::app) fn titlebar_height(height: f32, placement: IconPlacement) -> f32 {
    let base = (height * 0.22).clamp(8.0, 30.0);
    match placement {
        IconPlacement::Centered { .. } => base,
        IconPlacement::TopLeft { edge, top, .. } => base.max(edge + top * 2.0).min(height * 0.42),
    }
}

fn raster_logical_side(handle: &image::Handle, display_scale: f32) -> Option<f32> {
    match handle {
        image::Handle::Rgba { width, height, .. } => {
            Some(*width.min(height) as f32 / display_scale.max(0.01))
        }
        _ => None,
    }
}

struct PlaceholderSurface {
    inner: Rectangle,
    inner_radius: f32,
}

fn draw_placeholder_surface(
    frame: &mut canvas::Frame,
    bounds: Rectangle,
    colors: PlaceholderColors,
) -> Option<PlaceholderSurface> {
    if bounds.width <= 1.0 || bounds.height <= 1.0 {
        return None;
    }
    let radius = (bounds.width.min(bounds.height) * 0.11).clamp(2.5, 7.5);
    let base = canvas::Path::rounded_rectangle(bounds.position(), bounds.size(), radius.into());
    frame.fill(&base, colors.border);
    if bounds.width <= 2.0 || bounds.height <= 2.0 {
        return None;
    }
    let inner = Rectangle {
        x: bounds.x + 1.0,
        y: bounds.y + 1.0,
        width: bounds.width - 2.0,
        height: bounds.height - 2.0,
    };
    let inner_radius = (radius - 1.0).max(0.0);
    frame.fill(
        &canvas::Path::rounded_rectangle(inner.position(), inner.size(), inner_radius.into()),
        colors.surface,
    );
    Some(PlaceholderSurface {
        inner,
        inner_radius,
    })
}

fn draw_titlebar_strip(
    frame: &mut canvas::Frame,
    inner: Rectangle,
    inner_radius: f32,
    titlebar: f32,
    colors: PlaceholderColors,
) -> Option<Rectangle> {
    if inner.height < 24.0 || titlebar >= inner.height - 1.0 {
        return None;
    }
    let path = canvas::Path::rounded_rectangle(
        inner.position(),
        Size::new(inner.width, titlebar),
        iced::border::Radius {
            top_left: inner_radius,
            top_right: inner_radius,
            bottom_left: 0.0,
            bottom_right: 0.0,
        },
    );
    frame.fill(&path, colors.titlebar);
    frame.fill_rectangle(
        Point::new(inner.x, inner.y + titlebar - 0.5),
        Size::new(inner.width, 1.0),
        colors.border,
    );
    Some(Rectangle::new(
        inner.position(),
        Size::new(inner.width, titlebar),
    ))
}

fn icon_bounds(
    bounds: Rectangle,
    placement: IconPlacement,
    icon: Option<&image::Handle>,
    display_scale: f32,
) -> Rectangle {
    let requested = placement.edge().min(bounds.width).min(bounds.height);
    let edge = icon
        .and_then(|handle| raster_logical_side(handle, display_scale))
        .map_or(requested, |native| native.min(requested));
    let left = match placement {
        IconPlacement::Centered { .. } => bounds.x + (bounds.width - edge) / 2.0,
        IconPlacement::TopLeft { inset, .. } => bounds.x + inset.min(bounds.width),
    };
    let top = match placement {
        IconPlacement::Centered { .. } => bounds.y + (bounds.height - edge) / 2.0,
        IconPlacement::TopLeft { top, .. } => bounds.y + top.min(bounds.height),
    };
    Rectangle::new(Point::new(left, top), Size::new(edge, edge))
}

pub(in crate::app) fn draw_window_placeholder(
    frame: &mut canvas::Frame,
    bounds: Rectangle,
    palette: ThemePalette,
    icon: Option<&image::Handle>,
    placement: IconPlacement,
    display_scale: f32,
    opacity: f32,
) {
    let colors = placeholder_colors(palette).with_opacity(opacity);
    let Some(surface) = draw_placeholder_surface(frame, bounds, colors) else {
        return;
    };
    let inner = surface.inner;
    let inner_radius = surface.inner_radius;

    let titlebar = titlebar_height(inner.height, placement);
    draw_titlebar_strip(frame, inner, inner_radius, titlebar, colors);

    let content_height = (inner.height - titlebar).max(0.0);
    if inner.width >= 72.0 && content_height >= 18.0 {
        let bar_height = (content_height * 0.10).clamp(3.5, 7.0);
        for (offset, width_ratio) in [(0.22, 0.30), (0.42, 0.21)] {
            let bar = canvas::Path::rounded_rectangle(
                Point::new(
                    inner.x + inner.width * 0.12,
                    inner.y + titlebar + content_height * offset,
                ),
                Size::new(inner.width * width_ratio, bar_height),
                (bar_height / 2.0).into(),
            );
            frame.fill(&bar, colors.skeleton);
        }
    }

    draw_app_icon(frame, bounds, icon, placement, display_scale, opacity);
}

pub(in crate::app) fn draw_app_icon(
    frame: &mut canvas::Frame,
    bounds: Rectangle,
    icon: Option<&image::Handle>,
    placement: IconPlacement,
    display_scale: f32,
    opacity: f32,
) {
    let icon_bounds = icon_bounds(bounds, placement, icon, display_scale);
    draw_icon_at(frame, icon_bounds, icon, opacity);
}

fn draw_icon_at(
    frame: &mut canvas::Frame,
    icon_bounds: Rectangle,
    icon: Option<&image::Handle>,
    opacity: f32,
) {
    if icon_bounds.width <= 0.0 {
        return;
    }
    if let Some(handle) = icon {
        frame.draw_image(
            icon_bounds,
            canvas::Image::new(handle).opacity(opacity.clamp(0.0, 1.0)),
        );
    } else {
        frame.draw_svg(
            icon_bounds,
            iced::advanced::svg::Svg::new(fallback_icon().clone()).opacity(opacity.clamp(0.0, 1.0)),
        );
    }
}

fn normalized_title(title: &str) -> String {
    title.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn measure_title(text: &str, font_size: f32) -> f32 {
    let text = iced::advanced::text::Text {
        content: text,
        bounds: Size::new(100_000.0, f32::INFINITY),
        size: iced::Pixels(font_size),
        line_height: LineHeight::Relative(1.2),
        font: iced::Font::DEFAULT,
        align_x: Alignment::Left,
        align_y: iced::alignment::Vertical::Top,
        shaping: Shaping::default(),
        wrapping: Wrapping::None,
    };
    <iced::Renderer as iced::advanced::text::Renderer>::Paragraph::with_text(text).min_width()
}

fn fit_hidden_title(title: &str, max_width: f32, font_size: f32) -> String {
    let title = normalized_title(title);
    if title.is_empty() || max_width <= 0.0 {
        return String::new();
    }
    if measure_title(&title, font_size) <= max_width {
        return title;
    }
    const ELLIPSIS: &str = "...";
    if measure_title(ELLIPSIS, font_size) > max_width {
        return String::new();
    }
    let chars: Vec<char> = title.chars().collect();
    let mut low = 0usize;
    let mut high = chars.len();
    while low < high {
        let mid = (low + high + 1) / 2;
        let prefix: String = chars[..mid].iter().collect();
        let candidate = format!("{}...", prefix.trim_end());
        if measure_title(&candidate, font_size) <= max_width {
            low = mid;
        } else {
            high = mid - 1;
        }
    }
    let prefix: String = chars[..low].iter().collect();
    let prefix = prefix.trim_end();
    if prefix.is_empty() {
        ELLIPSIS.to_string()
    } else {
        format!("{prefix}...")
    }
}

struct HiddenPlaceholderMetrics {
    icon: Rectangle,
    title_center: Point,
    title_width: f32,
    font_size: f32,
}

fn hidden_metrics(
    inner: Rectangle,
    requested_edge: f32,
    icon: Option<&image::Handle>,
    display_scale: f32,
) -> HiddenPlaceholderMetrics {
    let font_size = (inner.height * 0.17).clamp(10.0, 12.0);
    let line_height = font_size * 1.2;
    let mut gap = (inner.height * 0.05).clamp(2.0, 4.0);
    let title_width = (inner.width - (inner.width * 0.08).clamp(4.0, 12.0) * 2.0).max(0.0);
    let native_edge = icon.and_then(|handle| raster_logical_side(handle, display_scale));
    let mut edge = native_edge
        .map_or(requested_edge, |native| native.min(requested_edge))
        .min(inner.width)
        .min(inner.height)
        .max(0.0);
    let mut group_height = edge + gap + line_height;
    if group_height > inner.height {
        gap = gap.min((inner.height - edge - line_height).max(0.0));
        group_height = edge + gap + line_height;
    }
    if group_height > inner.height {
        edge = edge.min((inner.height - line_height - 1.0).max(0.0));
        gap = 1.0_f32.min((inner.height - edge - line_height).max(0.0));
        group_height = edge + gap + line_height;
    }
    let top = inner.y + (inner.height - group_height).max(0.0) / 2.0;
    HiddenPlaceholderMetrics {
        icon: Rectangle::new(
            Point::new(inner.x + (inner.width - edge) / 2.0, top),
            Size::new(edge, edge),
        ),
        title_center: Point::new(
            inner.x + inner.width / 2.0,
            top + edge + gap + line_height / 2.0,
        ),
        title_width,
        font_size,
    }
}

pub(in crate::app) fn draw_hidden_placeholder(
    frame: &mut canvas::Frame,
    bounds: Rectangle,
    palette: ThemePalette,
    icon: Option<&image::Handle>,
    title: &str,
    icon_edge: f32,
    display_scale: f32,
    opacity: f32,
) {
    let colors = placeholder_colors(palette).with_opacity(opacity);
    let Some(surface) = draw_placeholder_surface(frame, bounds, colors) else {
        return;
    };
    let metrics = hidden_metrics(surface.inner, icon_edge, icon, display_scale);
    draw_icon_at(frame, metrics.icon, icon, opacity);
    if metrics.title_width > 0.0 {
        let title = fit_hidden_title(title, metrics.title_width, metrics.font_size);
        if !title.is_empty() {
            frame.fill_text(canvas::Text {
                content: title,
                position: metrics.title_center,
                max_width: metrics.title_width,
                color: colors.text,
                size: iced::Pixels(metrics.font_size),
                line_height: LineHeight::Relative(1.2),
                align_x: Alignment::Center,
                align_y: iced::alignment::Vertical::Center,
                ..Default::default()
            });
        }
    }
}

struct HiddenCardMetrics {
    icon: Rectangle,
    title_x: f32,
    title_center_y: f32,
    title_width: f32,
    font_size: f32,
}

fn hidden_card_metrics(
    bounds: Rectangle,
    inner: Rectangle,
    titlebar: Rectangle,
    placement: IconPlacement,
    icon: Option<&image::Handle>,
    display_scale: f32,
    reserved_right: f32,
) -> HiddenCardMetrics {
    let (requested, inset) = match placement {
        IconPlacement::TopLeft { edge, inset, .. } => (edge, inset),
        IconPlacement::Centered { edge } => (edge, 5.0),
    };
    let native = icon.and_then(|handle| raster_logical_side(handle, display_scale));
    let edge = native
        .map_or(requested, |native| native.min(requested))
        .min(requested)
        .min((titlebar.height - 2.0).max(0.0))
        .min(inner.width)
        .max(0.0);
    let icon_x = (bounds.x + inset.min(inner.width)).min(inner.x + inner.width - edge);
    let icon = Rectangle::new(
        Point::new(icon_x, titlebar.y + (titlebar.height - edge) / 2.0),
        Size::new(edge, edge),
    );
    let padding = (inner.width * 0.04).clamp(4.0, 10.0);
    let title_x = icon.x + icon.width + 6.0;
    let right = inner.x + inner.width - padding - reserved_right.max(0.0);
    let title_width = (right - title_x).max(0.0);
    let max_font = (titlebar.height / 1.2 - 0.5).max(6.0);
    let font_size = (inner.height * 0.17).clamp(10.0, 12.0).min(max_font);
    HiddenCardMetrics {
        icon,
        title_x,
        title_center_y: titlebar.y + titlebar.height / 2.0,
        title_width,
        font_size,
    }
}

pub(in crate::app) fn draw_hidden_card_placeholder(
    frame: &mut canvas::Frame,
    bounds: Rectangle,
    palette: ThemePalette,
    icon: Option<&image::Handle>,
    title: &str,
    placement: IconPlacement,
    display_scale: f32,
    opacity: f32,
    reserved_right: f32,
) {
    let colors = placeholder_colors(palette).with_opacity(opacity);
    let Some(surface) = draw_placeholder_surface(frame, bounds, colors) else {
        return;
    };
    let inner = surface.inner;
    let titlebar = titlebar_height(inner.height, placement);
    let Some(strip) = draw_titlebar_strip(frame, inner, surface.inner_radius, titlebar, colors)
    else {
        draw_app_icon(frame, bounds, icon, placement, display_scale, opacity);
        return;
    };
    let metrics = hidden_card_metrics(
        bounds,
        inner,
        strip,
        placement,
        icon,
        display_scale,
        reserved_right,
    );
    draw_icon_at(frame, metrics.icon, icon, opacity);
    if metrics.title_width > 0.0 {
        let title = fit_hidden_title(title, metrics.title_width, metrics.font_size);
        if !title.is_empty() {
            frame.fill_text(canvas::Text {
                content: title,
                position: Point::new(metrics.title_x, metrics.title_center_y),
                max_width: metrics.title_width,
                color: colors.text,
                size: iced::Pixels(metrics.font_size),
                line_height: LineHeight::Relative(1.2),
                align_x: Alignment::Left,
                align_y: iced::alignment::Vertical::Center,
                ..Default::default()
            });
        }
    }
}

#[derive(Clone)]
pub(in crate::app) struct IconCanvas {
    pub(in crate::app) icon: Option<image::Handle>,
    pub(in crate::app) placement: IconPlacement,
    pub(in crate::app) display_scale: f32,
}

impl canvas::Program<crate::app::Message> for IconCanvas {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &iced::Renderer,
        _theme: &iced::Theme,
        bounds: Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        draw_app_icon(
            &mut frame,
            Rectangle::new(Point::ORIGIN, bounds.size()),
            self.icon.as_ref(),
            self.placement,
            self.display_scale,
            1.0,
        );
        vec![frame.into_geometry()]
    }
}

#[derive(Clone)]
pub(in crate::app) struct PlaceholderCanvas {
    pub(in crate::app) palette: ThemePalette,
    pub(in crate::app) icon: Option<image::Handle>,
    pub(in crate::app) placement: IconPlacement,
    pub(in crate::app) display_scale: f32,
    pub(in crate::app) title: Option<String>,
}

impl canvas::Program<crate::app::Message> for PlaceholderCanvas {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &iced::Renderer,
        _theme: &iced::Theme,
        bounds: Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let bounds = Rectangle::new(Point::ORIGIN, bounds.size());
        if let Some(title) = self.title.as_deref() {
            draw_hidden_placeholder(
                &mut frame,
                bounds,
                self.palette,
                self.icon.as_ref(),
                title,
                self.placement.edge(),
                self.display_scale,
                1.0,
            );
        } else {
            draw_window_placeholder(
                &mut frame,
                bounds,
                self.palette,
                self.icon.as_ref(),
                self.placement,
                self.display_scale,
                1.0,
            );
        }
        vec![frame.into_geometry()]
    }
}

pub(in crate::app) fn pushpin() -> iced::widget::svg::Handle {
    static PIN: std::sync::OnceLock<iced::widget::svg::Handle> = std::sync::OnceLock::new();
    const ICON: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="13 9.5 36 47">
      <defs>
        <linearGradient id="needleGrad" x1="-1.35" y1="0" x2="1.35" y2="0" gradientUnits="userSpaceOnUse">
          <stop offset="0" stop-color="#f7fafc"/>
          <stop offset="0.38" stop-color="#d7e0e9"/>
          <stop offset="0.7" stop-color="#9aa7b6"/>
          <stop offset="1" stop-color="#677381"/>
        </linearGradient>
        <linearGradient id="bodyGrad" x1="-5.1" y1="0" x2="5.1" y2="0" gradientUnits="userSpaceOnUse">
          <stop offset="0" stop-color="#96101f"/>
          <stop offset="0.16" stop-color="#dc2938"/>
          <stop offset="0.36" stop-color="#ff6671"/>
          <stop offset="0.54" stop-color="#ee2939"/>
          <stop offset="0.82" stop-color="#c11526"/>
          <stop offset="1" stop-color="#870d1b"/>
        </linearGradient>
        <linearGradient id="skirtGrad" x1="-7" y1="0" x2="7" y2="5.5" gradientUnits="userSpaceOnUse">
          <stop offset="0" stop-color="#ff6570"/>
          <stop offset="0.42" stop-color="#ee2d3d"/>
          <stop offset="0.82" stop-color="#c01425"/>
          <stop offset="1" stop-color="#980e1d"/>
        </linearGradient>
        <linearGradient id="capTopGrad" x1="-6.5" y1="-21.5" x2="5.5" y2="-18" gradientUnits="userSpaceOnUse">
          <stop offset="0" stop-color="#ff8c93"/>
          <stop offset="0.4" stop-color="#f53a49"/>
          <stop offset="0.78" stop-color="#d1192a"/>
          <stop offset="1" stop-color="#a80f20"/>
        </linearGradient>
      </defs>
      <g transform="translate(28 35) rotate(32)">
        <path d="M -1.35 3.5 L 1.35 3.5 L 0.18 21.5 L -0.18 21.5 Z" fill="url(#needleGrad)" stroke="#5f6b79" stroke-width="0.42" stroke-linejoin="round"/>
        <path d="M -0.8 6.2 L -0.12 19.2" fill="none" stroke="#ffffff" stroke-width="0.58" stroke-linecap="round" opacity="0.85"/>
        <path d="M 0.96 4.8 L 0.18 19.6" fill="none" stroke="#505c69" stroke-width="0.36" stroke-linecap="round" opacity="0.45"/>

        <path d="M -5.2 -2.2 L 5.2 -2.2 C 5.7 -0.2 7.2 1.6 8.7 3.8 C 9.2 4.5 9.0 5.1 8.1 5.5 C 5.6 6.3 2.1 6.8 0 6.8 C -2.1 6.8 -5.6 6.3 -8.1 5.5 C -9.0 5.1 -9.2 4.5 -8.7 3.8 C -7.2 1.6 -5.7 -0.2 -5.2 -2.2 Z" fill="url(#skirtGrad)" stroke="#8f0e1c" stroke-width="0.62" stroke-linejoin="round"/>
        <path d="M -6.1 0.5 C -6.8 1.5 -7.5 2.4 -8.1 3.4" fill="none" stroke="#ffd5d8" stroke-width="0.8" stroke-linecap="round" opacity="0.42"/>
        <path d="M -7.2 4.8 C -4.8 5.7 -2.2 6.0 0 6.0 C 2.2 6.0 4.8 5.7 7.2 4.8" fill="none" stroke="#7e0b18" stroke-width="0.54" stroke-linecap="round" opacity="0.55"/>
        <path d="M -4.6 -17.5 L 4.6 -17.5 L 5.1 -1.9 L -5.1 -1.9 Z" fill="url(#bodyGrad)" stroke="#8c0d1b" stroke-width="0.58" stroke-linejoin="round"/>
        <rect x="-2.8" y="-15.6" width="1.5" height="9.8" rx="0.75" fill="#ffffff" opacity="0.33"/>
        <ellipse cx="0" cy="-16" rx="4.2" ry="1" fill="#720916" opacity="0.24"/>

        <ellipse cx="0" cy="-17.5" rx="8.2" ry="2.9" fill="#a21020" stroke="#7f0b18" stroke-width="0.55"/>
        <rect x="-8.2" y="-19.9" width="16.4" height="2.4" fill="#be1526"/>
        <path d="M -8.2 -19.9 L -8.2 -17.5 M 8.2 -19.9 L 8.2 -17.5" fill="none" stroke="#810c19" stroke-width="0.55"/>
        <ellipse cx="0" cy="-19.9" rx="8.2" ry="2.9" fill="url(#capTopGrad)" stroke="#860c19" stroke-width="0.58"/>
        <ellipse cx="-2.1" cy="-20.6" rx="3.2" ry="0.86" fill="#ffffff" opacity="0.38"/>
        <ellipse cx="-3.3" cy="-20.78" rx="1.15" ry="0.38" fill="#ffffff" opacity="0.82"/>
      </g>
    </svg>"##;
    PIN.get_or_init(|| iced::widget::svg::Handle::from_memory(ICON))
        .clone()
}

#[test]
fn placeholder_geometry_respects_placement_and_native_icon_size() {
    let bounds = Rectangle::new(Point::new(10.0, 20.0), Size::new(120.0, 76.0));
    let centered = icon_bounds(bounds, IconPlacement::Centered { edge: 24.0 }, None, 1.0);
    assert_eq!(
        centered,
        Rectangle::new(Point::new(58.0, 46.0), Size::new(24.0, 24.0))
    );

    let top_left = icon_bounds(
        bounds,
        IconPlacement::TopLeft {
            edge: 20.0,
            inset: 5.0,
            top: 3.0,
        },
        None,
        1.0,
    );
    assert_eq!(
        top_left,
        Rectangle::new(Point::new(15.0, 23.0), Size::new(20.0, 20.0))
    );

    let native = image::Handle::from_rgba(32, 32, vec![0; 32 * 32 * 4]);
    let scaled = icon_bounds(
        bounds,
        IconPlacement::Centered { edge: 32.0 },
        Some(&native),
        2.0,
    );
    assert_eq!(scaled.width, 16.0);
    assert_eq!(scaled.x + scaled.width / 2.0, bounds.x + bounds.width / 2.0);

    let small_native = image::Handle::from_rgba(16, 16, vec![0; 16 * 16 * 4]);
    let limited = icon_bounds(
        bounds,
        IconPlacement::Centered { edge: 32.0 },
        Some(&small_native),
        1.0,
    );
    assert_eq!(limited.width, 16.0);
    assert_eq!(limited.height, 16.0);
    assert_eq!(
        limited.x + limited.width / 2.0,
        bounds.x + bounds.width / 2.0
    );
    assert_eq!(
        limited.y + limited.height / 2.0,
        bounds.y + bounds.height / 2.0
    );

    let medium = super::layout_icon_placement(Size::new(200.0, 126.0));
    let medium_bounds = Rectangle::new(Point::ORIGIN, Size::new(198.0, 124.0));
    let placed = icon_bounds(medium_bounds, medium, Some(&native), 1.0);
    assert_eq!(
        placed,
        Rectangle::new(Point::new(5.0, 3.0), Size::new(20.0, 20.0))
    );
    assert_eq!(
        titlebar_height(medium_bounds.height, medium),
        medium_bounds.height * 0.22
    );
    let large = super::layout_icon_placement(Size::new(320.0, 200.0));
    assert_eq!(titlebar_height(198.0, large), 30.0);
    assert_eq!(
        titlebar_height(74.0, IconPlacement::Centered { edge: 24.0 }),
        74.0 * 0.22
    );
}

#[test]
fn placeholder_colors_are_theme_derived_and_fallback_is_cached() {
    let (_, light) = ThemePalette::resolve(crate::settings::ThemeMode::Light, false);
    let (_, dark) = ThemePalette::resolve(crate::settings::ThemeMode::Dark, true);
    let light = placeholder_colors(light);
    let dark = placeholder_colors(dark);
    assert!(light.surface.r > 0.8 && dark.surface.r < 0.3);
    assert_ne!(light.surface, dark.surface);
    assert_ne!(light.titlebar, dark.titlebar);
    assert_ne!(light.skeleton, dark.skeleton);
    assert_ne!(light.text, dark.text);
    assert!(std::ptr::eq(fallback_icon(), fallback_icon()));
}

#[cfg(test)]
fn transparent_icon(side: u32, border: u32, color: [u8; 4]) -> image::Handle {
    let mut pixels = vec![0u8; (side * side * 4) as usize];
    for y in border..side.saturating_sub(border) {
        for x in border..side.saturating_sub(border) {
            let offset = ((y * side + x) * 4) as usize;
            pixels[offset..offset + 4].copy_from_slice(&color);
        }
    }
    image::Handle::from_rgba(side, side, pixels)
}

#[cfg(test)]
fn render_placeholder(
    palette: ThemePalette,
    icon: Option<image::Handle>,
    placement: IconPlacement,
    size: Size,
    scale: f32,
) -> (Size<u32>, Vec<u8>) {
    render_canvas(
        palette,
        PlaceholderCanvas {
            palette,
            icon,
            placement,
            display_scale: scale,
            title: None,
        },
        size,
        scale,
    )
}

#[cfg(test)]
fn render_hidden_placeholder(
    palette: ThemePalette,
    icon: Option<image::Handle>,
    title: &str,
    edge: f32,
    size: Size,
    scale: f32,
) -> (Size<u32>, Vec<u8>) {
    render_canvas(
        palette,
        PlaceholderCanvas {
            palette,
            icon,
            placement: IconPlacement::Centered { edge },
            display_scale: scale,
            title: Some(title.to_string()),
        },
        size,
        scale,
    )
}

#[cfg(test)]
fn render_canvas(
    palette: ThemePalette,
    placeholder: PlaceholderCanvas,
    size: Size,
    scale: f32,
) -> (Size<u32>, Vec<u8>) {
    render_program(palette, placeholder, size, scale)
}

#[cfg(test)]
fn render_program<P>(
    palette: ThemePalette,
    program: P,
    size: Size,
    scale: f32,
) -> (Size<u32>, Vec<u8>)
where
    P: canvas::Program<crate::app::Message> + 'static,
{
    use iced::advanced::renderer::{Headless, Style};
    use iced_runtime::{user_interface::Cache, UserInterface};
    let theme = palette.iced_theme();
    let mut renderer = iced::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.0));
    let mut ui: UserInterface<crate::app::Message, iced::Theme, iced::Renderer> =
        UserInterface::build(
            canvas(program).width(size.width).height(size.height),
            size,
            Cache::default(),
            &mut renderer,
        );
    ui.draw(
        &mut renderer,
        &theme,
        &Style {
            text_color: theme.palette().text,
        },
        iced::mouse::Cursor::Unavailable,
    );
    let physical = Size::new(
        (size.width * scale).round() as u32,
        (size.height * scale).round() as u32,
    );
    let rgba = renderer.screenshot(physical, scale, palette.screen_bg);
    (physical, rgba)
}

#[cfg(test)]
#[derive(Clone)]
struct HiddenCardCanvas {
    palette: ThemePalette,
    icon: Option<image::Handle>,
    title: String,
    placement: IconPlacement,
    display_scale: f32,
    reserved_right: f32,
}

#[cfg(test)]
impl canvas::Program<crate::app::Message> for HiddenCardCanvas {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &iced::Renderer,
        _theme: &iced::Theme,
        bounds: Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let bounds = Rectangle::new(Point::ORIGIN, bounds.size());
        draw_hidden_card_placeholder(
            &mut frame,
            bounds,
            self.palette,
            self.icon.as_ref(),
            &self.title,
            self.placement,
            self.display_scale,
            1.0,
            self.reserved_right,
        );
        vec![frame.into_geometry()]
    }
}

#[cfg(test)]
fn render_hidden_card(
    palette: ThemePalette,
    icon: Option<image::Handle>,
    title: &str,
    placement: IconPlacement,
    size: Size,
    scale: f32,
    reserved_right: f32,
) -> (Size<u32>, Vec<u8>) {
    render_program(
        palette,
        HiddenCardCanvas {
            palette,
            icon,
            title: title.to_string(),
            placement,
            display_scale: scale,
            reserved_right,
        },
        size,
        scale,
    )
}

#[cfg(test)]
fn render_icon(
    palette: ThemePalette,
    icon: Option<image::Handle>,
    placement: IconPlacement,
    size: Size,
    scale: f32,
) -> (Size<u32>, Vec<u8>) {
    use iced::advanced::renderer::{Headless, Style};
    use iced_runtime::{user_interface::Cache, UserInterface};
    let theme = palette.iced_theme();
    let mut renderer = iced::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.0));
    let mut ui: UserInterface<crate::app::Message, iced::Theme, iced::Renderer> =
        UserInterface::build(
            canvas(IconCanvas {
                icon,
                placement,
                display_scale: scale,
            })
            .width(size.width)
            .height(size.height),
            size,
            Cache::default(),
            &mut renderer,
        );
    ui.draw(
        &mut renderer,
        &theme,
        &Style {
            text_color: theme.palette().text,
        },
        iced::mouse::Cursor::Unavailable,
    );
    let physical = Size::new(
        (size.width * scale).round() as u32,
        (size.height * scale).round() as u32,
    );
    let rgba = renderer.screenshot(physical, scale, palette.screen_bg);
    (physical, rgba)
}

#[cfg(test)]
fn pixel(rgba: &[u8], size: Size<u32>, x: u32, y: u32) -> [u8; 3] {
    let offset = ((y * size.width + x) * 4) as usize;
    [rgba[offset], rgba[offset + 1], rgba[offset + 2]]
}

#[cfg(test)]
fn color_bounds(
    rgba: &[u8],
    size: Size<u32>,
    predicate: impl Fn([u8; 3]) -> bool,
) -> Option<(u32, u32, u32, u32)> {
    let mut bounds: Option<(u32, u32, u32, u32)> = None;
    for y in 0..size.height {
        for x in 0..size.width {
            if !predicate(pixel(rgba, size, x, y)) {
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

#[cfg(test)]
fn changed_bounds(left: &[u8], right: &[u8], size: Size<u32>) -> Option<(u32, u32, u32, u32)> {
    let mut bounds: Option<(u32, u32, u32, u32)> = None;
    for y in 0..size.height {
        for x in 0..size.width {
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

#[cfg(test)]
fn magenta(pixel: [u8; 3]) -> bool {
    pixel[0] > 200 && pixel[1] < 80 && pixel[2] > 200
}

#[cfg(test)]
fn fallback_blue(pixel: [u8; 3]) -> bool {
    pixel[0] < 150 && pixel[1] > 80 && pixel[2] > 190
}

#[cfg(test)]
fn luma(pixel: [u8; 3]) -> u32 {
    u32::from(pixel[0]) * 30 + u32::from(pixel[1]) * 59 + u32::from(pixel[2]) * 11
}

#[test]
fn placeholder_canvas_preserves_icon_transparency_and_vector_fallback() {
    let (_, light) = ThemePalette::resolve(crate::settings::ThemeMode::Light, false);
    let (_, dark) = ThemePalette::resolve(crate::settings::ThemeMode::Dark, true);
    let magenta_icon = transparent_icon(32, 2, [255, 0, 255, 255]);
    for (name, palette) in [("light", light), ("dark", dark)] {
        let (size, rgba) = render_placeholder(
            palette,
            Some(magenta_icon.clone()),
            IconPlacement::Centered { edge: 32.0 },
            Size::new(120.0, 68.0),
            1.0,
        );
        let bounds = color_bounds(&rgba, size, magenta).expect("missing centered icon");
        let width = bounds.2 - bounds.0 + 1;
        let height = bounds.3 - bounds.1 + 1;
        assert!(
            (26..=29).contains(&width) && (26..=29).contains(&height),
            "{name}: transparent border was lost: {width}x{height}"
        );
        let center_x = (bounds.0 + bounds.2) as f32 / 2.0;
        let center_y = (bounds.1 + bounds.3) as f32 / 2.0;
        assert!((center_x - 60.0).abs() <= 1.5, "{name}: {center_x}");
        assert!((center_y - 34.0).abs() <= 1.5, "{name}: {center_y}");
        let corner = pixel(&rgba, size, 0, 0);
        assert!(corner != [255, 0, 255], "{name}: icon covered corner");
        if name == "dark" {
            assert!(luma(corner) / 100 < 140, "{name}: white placeholder leaked");
        } else {
            assert!(luma(corner) / 100 > 150, "{name}: surface was not light");
        }
    }

    let small_icon = transparent_icon(16, 1, [255, 0, 255, 255]);
    let (size, rgba) = render_placeholder(
        light,
        Some(small_icon),
        IconPlacement::Centered { edge: 32.0 },
        Size::new(120.0, 68.0),
        2.0,
    );
    let bounds = color_bounds(&rgba, size, magenta).expect("missing scaled icon");
    let width = bounds.2 - bounds.0 + 1;
    assert!(
        (12..=15).contains(&width),
        "16px source was upscaled to {width} physical pixels"
    );
    let center_x = (bounds.0 + bounds.2) as f32 / 2.0;
    let center_y = (bounds.1 + bounds.3) as f32 / 2.0;
    assert!((center_x - 120.0).abs() <= 2.0, "{center_x}");
    assert!((center_y - 68.0).abs() <= 2.0, "{center_y}");

    let (size, rgba) = render_placeholder(
        light,
        Some(transparent_icon(32, 2, [255, 0, 255, 255])),
        IconPlacement::TopLeft {
            edge: 20.0,
            inset: 5.0,
            top: 3.0,
        },
        Size::new(200.0, 126.0),
        1.0,
    );
    let bounds = color_bounds(&rgba, size, magenta).expect("missing top-left icon");
    assert!((bounds.0 as i32 - 6).abs() <= 1, "{bounds:?}");
    assert!((bounds.1 as i32 - 4).abs() <= 1, "{bounds:?}");
    assert!(bounds.2 <= 24 && bounds.3 <= 24, "{bounds:?}");

    let (size, rgba) = render_placeholder(
        dark,
        None,
        IconPlacement::Centered { edge: 32.0 },
        Size::new(120.0, 68.0),
        1.0,
    );
    let bounds = color_bounds(&rgba, size, fallback_blue).expect("missing vector fallback");
    let width = bounds.2 - bounds.0 + 1;
    let height = bounds.3 - bounds.1 + 1;
    assert!(
        (24..=31).contains(&width) && (24..=31).contains(&height),
        "fallback was not centered at 32px: {width}x{height}"
    );
    let center_x = (bounds.0 + bounds.2) as f32 / 2.0;
    let center_y = (bounds.1 + bounds.3) as f32 / 2.0;
    assert!((center_x - 60.0).abs() <= 1.5, "{center_x}");
    assert!((center_y - 34.0).abs() <= 1.5, "{center_y}");
    let white = rgba
        .chunks_exact(4)
        .filter(|pixel| pixel[0] > 240 && pixel[1] > 240 && pixel[2] > 240)
        .count();
    assert!(
        white * 100 / ((size.width * size.height) as usize) < 20,
        "dark fallback still paints a white page"
    );
}

#[test]
fn hidden_placeholder_centers_icon_and_title_and_uses_vector_fallback() {
    let (_, light) = ThemePalette::resolve(crate::settings::ThemeMode::Light, false);
    let (_, dark) = ThemePalette::resolve(crate::settings::ThemeMode::Dark, true);
    let magenta_icon = transparent_icon(32, 2, [255, 0, 255, 255]);
    for (name, palette) in [("light", light), ("dark", dark)] {
        let size = Size::new(120.0, 68.0);
        let (pixels, rgba) = render_hidden_placeholder(
            palette,
            Some(magenta_icon.clone()),
            "Quarterly report",
            32.0,
            size,
            1.0,
        );
        let (_, empty) =
            render_hidden_placeholder(palette, Some(magenta_icon.clone()), "", 32.0, size, 1.0);
        let icon = color_bounds(&rgba, pixels, magenta).expect("missing hidden icon");
        let title = changed_bounds(&rgba, &empty, pixels).expect("missing hidden title");
        assert!(
            title.1 > icon.3,
            "{name}: title {title:?} overlaps {icon:?}"
        );
        let center_x = (icon.0 + icon.2) as f32 / 2.0;
        let center_y = (icon.1 + title.3) as f32 / 2.0;
        assert!((center_x - 60.0).abs() <= 1.5, "{name}: {center_x}");
        assert!((center_y - 34.0).abs() <= 2.0, "{name}: {center_y}");
        assert!(
            title.0 > 0 && title.2 + 1 < pixels.width && title.3 + 1 < pixels.height,
            "{name}: title escaped placeholder: {title:?}"
        );
        let surface = placeholder_colors(palette).surface.into_rgba8();
        let expected = [surface[0], surface[1], surface[2]];
        for (x, y) in [(10, 10), (10, 57)] {
            assert_eq!(
                pixel(&rgba, pixels, x, y),
                expected,
                "{name}: hidden placeholder painted a skeleton or titlebar at {x},{y}"
            );
        }
    }

    let (pixels, rgba) =
        render_hidden_placeholder(light, None, "Fallback", 32.0, Size::new(120.0, 68.0), 1.0);
    let bounds = color_bounds(&rgba, pixels, fallback_blue).expect("missing vector fallback");
    let width = bounds.2 - bounds.0 + 1;
    let height = bounds.3 - bounds.1 + 1;
    assert!((24..=31).contains(&width) && (24..=31).contains(&height));
    let center_x = (bounds.0 + bounds.2) as f32 / 2.0;
    assert!((center_x - 60.0).abs() <= 1.5, "{center_x}");

    let (pixels, rgba) = render_hidden_placeholder(
        light,
        Some(magenta_icon),
        "Scaled",
        32.0,
        Size::new(120.0, 68.0),
        1.5,
    );
    let bounds = color_bounds(&rgba, pixels, magenta).expect("missing scaled hidden icon");
    let center_x = (bounds.0 + bounds.2) as f32 / 2.0;
    assert!((center_x - 90.0).abs() <= 2.0, "{center_x}");
}

#[test]
fn hidden_title_truncates_to_width_and_stays_single_line() {
    let long = "A very long window title\nwith 中文字符 and a lengthy suffix";
    let fitted = fit_hidden_title(long, 90.0, 11.0);
    assert!(fitted.ends_with("..."));
    assert!(!fitted.contains('\n'));
    assert!(measure_title(&fitted, 11.0) <= 90.0, "{fitted}");
    assert_eq!(
        fit_hidden_title("  Short\n 标题  ", 200.0, 11.0),
        "Short 标题"
    );
    assert_eq!(fit_hidden_title("x", 0.0, 11.0), "");
}

#[test]
fn hidden_placeholder_geometry_centers_the_icon_title_group() {
    let inner = Rectangle::new(Point::new(1.0, 1.0), Size::new(198.0, 124.0));
    let native = image::Handle::from_rgba(32, 32, vec![0; 32 * 32 * 4]);
    let metrics = hidden_metrics(inner, 24.0, Some(&native), 1.0);
    let line_height = metrics.font_size * 1.2;
    let group_top = metrics.icon.y;
    let group_bottom = metrics.title_center.y + line_height / 2.0;
    let center_y = (group_top + group_bottom) / 2.0;
    assert!((center_y - (inner.y + inner.height / 2.0)).abs() < 0.01);
    assert_eq!(metrics.icon.width, 24.0);
    assert_eq!(
        metrics.icon.x + metrics.icon.width / 2.0,
        inner.x + inner.width / 2.0
    );
    assert!(metrics.title_width > 0.0);
}

#[test]
fn hidden_card_geometry_centers_icon_and_title_inside_titlebar() {
    fn placement_inset(placement: IconPlacement) -> f32 {
        match placement {
            IconPlacement::TopLeft { inset, .. } => inset,
            IconPlacement::Centered { .. } => 5.0,
        }
    }
    let native = image::Handle::from_rgba(32, 32, vec![0; 32 * 32 * 4]);
    for (card_size, canvas_size, placement, expected_edge) in [
        (
            Size::new(120.0, 76.0),
            Size::new(118.0, 74.0),
            super::layout_icon_placement(Size::new(120.0, 76.0)),
            13.84,
        ),
        (
            Size::new(200.0, 126.0),
            Size::new(198.0, 124.0),
            super::layout_icon_placement(Size::new(200.0, 126.0)),
            20.0,
        ),
        (
            Size::new(320.0, 200.0),
            Size::new(318.0, 198.0),
            super::layout_icon_placement(Size::new(320.0, 200.0)),
            24.0,
        ),
    ] {
        let bounds = Rectangle::new(Point::ORIGIN, canvas_size);
        let inner = Rectangle::new(
            Point::new(1.0, 1.0),
            Size::new(canvas_size.width - 2.0, canvas_size.height - 2.0),
        );
        let height = titlebar_height(inner.height, placement);
        let strip = Rectangle::new(inner.position(), Size::new(inner.width, height));
        assert_eq!(strip.x, inner.x);
        assert_eq!(strip.y, inner.y);
        assert_eq!(strip.width, inner.width);
        let metrics = hidden_card_metrics(bounds, inner, strip, placement, Some(&native), 1.0, 0.0);
        assert!(
            (metrics.icon.width - expected_edge).abs() < 0.01,
            "{card_size:?}: icon edge {} vs {expected_edge}",
            metrics.icon.width
        );
        assert_eq!(metrics.icon.height, metrics.icon.width);
        let icon_center_y = metrics.icon.y + metrics.icon.height / 2.0;
        assert!(
            (icon_center_y - (strip.y + strip.height / 2.0)).abs() < 0.01,
            "{card_size:?}: icon center {icon_center_y} vs titlebar center {}",
            strip.y + strip.height / 2.0
        );
        assert!(metrics.icon.y >= strip.y);
        assert!(metrics.icon.y + metrics.icon.height <= strip.y + strip.height);
        assert_eq!(metrics.icon.x, bounds.x + placement_inset(placement));
        assert!(metrics.title_x > metrics.icon.x + metrics.icon.width);
        assert_eq!(
            metrics.title_center_y,
            strip.y + strip.height / 2.0,
            "{card_size:?}: title must be centered in the titlebar"
        );
        assert!(metrics.title_width > 0.0);

        let reserved =
            hidden_card_metrics(bounds, inner, strip, placement, Some(&native), 1.0, 22.0);
        assert!(
            (metrics.title_width - reserved.title_width - 22.0).abs() < 0.01,
            "{card_size:?}: reserved pin space did not shorten the title"
        );
    }

    let bounds = Rectangle::new(Point::ORIGIN, Size::new(198.0, 124.0));
    let inner = Rectangle::new(Point::new(1.0, 1.0), Size::new(196.0, 122.0));
    let placement = super::layout_icon_placement(Size::new(200.0, 126.0));
    let strip = Rectangle::new(
        inner.position(),
        Size::new(inner.width, titlebar_height(inner.height, placement)),
    );
    let small_native = image::Handle::from_rgba(16, 16, vec![0; 16 * 16 * 4]);
    let metrics = hidden_card_metrics(
        bounds,
        inner,
        strip,
        placement,
        Some(&small_native),
        2.0,
        0.0,
    );
    assert_eq!(metrics.icon.width, 8.0);
}

#[test]
fn hidden_card_renders_icon_and_title_centered_inside_titlebar() {
    let (_, light) = ThemePalette::resolve(crate::settings::ThemeMode::Light, false);
    let (_, dark) = ThemePalette::resolve(crate::settings::ThemeMode::Dark, true);
    let magenta_icon = transparent_icon(32, 2, [255, 0, 255, 255]);
    for (name, palette) in [("light", light), ("dark", dark)] {
        for (card_size, canvas_size) in [
            (Size::new(120.0, 76.0), Size::new(118.0, 74.0)),
            (Size::new(200.0, 126.0), Size::new(198.0, 124.0)),
            (Size::new(320.0, 200.0), Size::new(318.0, 198.0)),
        ] {
            let placement = super::layout_icon_placement(card_size);
            let inner = Rectangle::new(
                Point::new(1.0, 1.0),
                Size::new(canvas_size.width - 2.0, canvas_size.height - 2.0),
            );
            let bar_height = titlebar_height(inner.height, placement);
            let bar_top = inner.y;
            let bar_bottom = inner.y + bar_height;
            let bar_center = (bar_top + bar_bottom) / 2.0;
            let (pixels, rgba) = render_hidden_card(
                palette,
                Some(magenta_icon.clone()),
                "REPORT WINDOW",
                placement,
                canvas_size,
                1.0,
                0.0,
            );
            let (_, short) = render_hidden_card(
                palette,
                Some(magenta_icon.clone()),
                "M",
                placement,
                canvas_size,
                1.0,
                0.0,
            );
            let icon = color_bounds(&rgba, pixels, magenta).expect("missing hidden card icon");
            let title = changed_bounds(&rgba, &short, pixels).expect("missing hidden card title");
            let icon_center_y = (icon.1 + icon.3) as f32 / 2.0;
            assert!(
                icon.1 as f32 >= bar_top - 1.0 && icon.3 as f32 <= bar_bottom + 1.0,
                "{name} {card_size:?}: icon {icon:?} left titlebar {bar_top}..{bar_bottom}"
            );
            assert!(
                (icon_center_y - bar_center).abs() <= 1.5,
                "{name} {card_size:?}: icon center {icon_center_y} vs titlebar center {bar_center}"
            );
            let title_center_y = (title.1 + title.3) as f32 / 2.0;
            assert!(
                title.1 as f32 >= bar_top - 1.0 && title.3 as f32 <= bar_bottom + 1.0,
                "{name} {card_size:?}: title {title:?} left titlebar {bar_top}..{bar_bottom}"
            );
            assert!(
                (title_center_y - bar_center).abs() <= 3.0,
                "{name} {card_size:?}: title center {title_center_y} vs titlebar center {bar_center}"
            );
            assert!(
                title.0 > icon.2,
                "{name} {card_size:?}: title {title:?} overlaps icon {icon:?}"
            );
            assert!(
                title.2 + 1 < pixels.width && title.3 + 1 < pixels.height,
                "{name} {card_size:?}: title escaped placeholder: {title:?}"
            );
            let colors = placeholder_colors(palette);
            let titlebar = colors.titlebar.into_rgba8();
            let surface = colors.surface.into_rgba8();
            let fill_x = pixels.width - 12;
            assert_eq!(
                pixel(&rgba, pixels, fill_x, 2),
                [titlebar[0], titlebar[1], titlebar[2]],
                "{name} {card_size:?}: hidden card lost its titlebar strip"
            );
            let content_y = (bar_bottom + 8.0) as u32;
            assert_eq!(
                pixel(&rgba, pixels, pixels.width / 2, content_y),
                [surface[0], surface[1], surface[2]],
                "{name} {card_size:?}: hidden card painted content below the titlebar"
            );
        }

        let medium = Size::new(198.0, 124.0);
        let placement = super::layout_icon_placement(Size::new(200.0, 126.0));
        let bar_height = titlebar_height(medium.height - 2.0, placement);
        let bar_top = 1.0;
        let bar_center = bar_top + bar_height / 2.0;
        let (pixels, rgba) =
            render_hidden_card(palette, None, "Fallback", placement, medium, 1.0, 0.0);
        let bounds = color_bounds(&rgba, pixels, fallback_blue).expect("missing card fallback");
        let center_y = (bounds.1 + bounds.3) as f32 / 2.0;
        assert!(
            bounds.1 as f32 >= bar_top - 1.0 && bounds.3 as f32 <= bar_top + bar_height + 1.0,
            "{name}: fallback {bounds:?} left titlebar"
        );
        assert!(
            (center_y - bar_center).abs() <= 1.5,
            "{name}: fallback center {center_y} vs titlebar center {bar_center}"
        );
    }
}

#[test]
fn icon_canvas_is_transparent_and_reuses_native_icon_fitting() {
    let (_, light) = ThemePalette::resolve(crate::settings::ThemeMode::Light, false);
    let (_, dark) = ThemePalette::resolve(crate::settings::ThemeMode::Dark, true);
    let icon = transparent_icon(32, 4, [255, 0, 255, 255]);
    for (name, palette) in [("light", light), ("dark", dark)] {
        let (size, rgba) = render_icon(
            palette,
            Some(icon.clone()),
            IconPlacement::Centered { edge: 32.0 },
            Size::new(32.0, 32.0),
            1.0,
        );
        let corner = pixel(&rgba, size, 0, 0);
        let expected = [
            (palette.screen_bg.r * 255.0).round() as u8,
            (palette.screen_bg.g * 255.0).round() as u8,
            (palette.screen_bg.b * 255.0).round() as u8,
        ];
        assert_eq!(corner, expected, "{name}: icon canvas painted a background");
        let bounds = color_bounds(&rgba, size, magenta).expect("missing icon");
        let (width, height) = (bounds.2 - bounds.0 + 1, bounds.3 - bounds.1 + 1);
        assert!(
            (23..=25).contains(&width) && (23..=25).contains(&height),
            "{name}: icon size {width}x{height}"
        );
        let center_x = (bounds.0 + bounds.2) as f32 / 2.0;
        let center_y = (bounds.1 + bounds.3) as f32 / 2.0;
        assert!((center_x - 16.0).abs() <= 1.0 && (center_y - 16.0).abs() <= 1.0);

        let (size, rgba) = render_icon(
            palette,
            None,
            IconPlacement::Centered { edge: 32.0 },
            Size::new(32.0, 32.0),
            1.0,
        );
        assert_eq!(
            pixel(&rgba, size, 0, 0),
            expected,
            "{name}: fallback painted a page"
        );
        let bounds = color_bounds(&rgba, size, fallback_blue).expect("missing fallback");
        let width = bounds.2 - bounds.0 + 1;
        let height = bounds.3 - bounds.1 + 1;
        assert!(
            (24..=32).contains(&width) && (24..=32).contains(&height),
            "{name}: fallback size {width}x{height}"
        );
    }

    let (size, rgba) = render_icon(
        light,
        Some(transparent_icon(16, 1, [255, 0, 255, 255])),
        IconPlacement::Centered { edge: 32.0 },
        Size::new(32.0, 32.0),
        2.0,
    );
    let bounds = color_bounds(&rgba, size, magenta).expect("missing scaled icon");
    let width = bounds.2 - bounds.0 + 1;
    assert!(
        (12..=15).contains(&width),
        "16px source was upscaled to {width} physical pixels"
    );
}
