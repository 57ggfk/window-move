#![forbid(unsafe_code)]

pub(crate) mod strip;
use crate::model::{Rect, Screen, WindowInfo, WindowState, WindowTarget};
use crate::search::window_matches_query;
use iced::{Point, Rectangle, Size};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum LayoutDirection {
    #[default]
    Auto,
    Portrait,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayoutAxis {
    Horizontal,
    Portrait,
}

#[derive(Clone)]
pub struct LayoutGeometry {
    pub axis: LayoutAxis,
    pub screen_real_rects: Vec<Rect>,
    pub screen_rects: Vec<Rect>,
    pub scales: Vec<f32>,
}

/// Compute screen rects and per-screen scale for a layout canvas.
/// `client` is the available widget size. `width_margin` reserves space for a
/// side panel; `top_margin` reserves space for a toolbar.
pub fn layout_geometry(
    screens: &[Screen],
    client: Rect,
    direction: LayoutDirection,
    width_margin: i32,
    top_margin: i32,
) -> Option<LayoutGeometry> {
    let first = screens.first()?;
    let bounds = screens.iter().fold(first.rect, |a, s| Rect {
        left: a.left.min(s.rect.left),
        top: a.top.min(s.rect.top),
        right: a.right.max(s.rect.right),
        bottom: a.bottom.max(s.rect.bottom),
    });
    let pad = 20;
    let width = (client.width() - width_margin - pad * 2).max(100);
    let axis = match direction {
        LayoutDirection::Portrait => LayoutAxis::Portrait,
        LayoutDirection::Auto => {
            if client.width() < 800 || client.height() > client.width() {
                LayoutAxis::Portrait
            } else {
                LayoutAxis::Horizontal
            }
        }
    };
    if axis == LayoutAxis::Horizontal {
        let (virtual_w, virtual_h) = (bounds.width(), bounds.height());
        let scale = (width as f32 / virtual_w.max(1) as f32).min(
            (client.height() - top_margin - pad * 2).max(100) as f32 / virtual_h.max(1) as f32,
        );
        let screen_rects = screens
            .iter()
            .map(|s| Rect {
                left: pad + ((s.rect.left - bounds.left) as f32 * scale) as i32,
                top: top_margin + pad + ((s.rect.top - bounds.top) as f32 * scale) as i32,
                right: pad + ((s.rect.right - bounds.left) as f32 * scale) as i32,
                bottom: top_margin + pad + ((s.rect.bottom - bounds.top) as f32 * scale) as i32,
            })
            .collect();
        Some(LayoutGeometry {
            axis,
            screen_real_rects: screens.iter().map(|s| s.rect).collect(),
            screen_rects,
            scales: vec![scale; screens.len()],
        })
    } else {
        let mut y = top_margin + pad;
        let mut screen_rects = Vec::with_capacity(screens.len());
        let mut scales = Vec::with_capacity(screens.len());
        for s in screens {
            let (w, h) = (s.rect.width(), s.rect.height());
            let scale = width as f32 / w.max(1) as f32;
            let height = (h as f32 * scale) as i32;
            screen_rects.push(Rect {
                left: pad,
                top: y,
                right: pad + width,
                bottom: y + height,
            });
            scales.push(scale);
            y += height;
        }
        Some(LayoutGeometry {
            axis,
            screen_real_rects: screens.iter().map(|s| s.rect).collect(),
            screen_rects,
            scales,
        })
    }
}

/// Map a window's real rect into a layout canvas rect.
pub fn layout_card_rect(win: &WindowInfo, geo: &LayoutGeometry) -> Rect {
    let index = win.screen.min(geo.screen_rects.len().saturating_sub(1));
    let Some(&canvas) = geo.screen_rects.get(index) else {
        return Rect::default();
    };
    let projected = virtual_to_canvas(win.rect, geo, index);
    if win.state == WindowState::Maximized {
        Rect {
            left: projected.left.max(canvas.left),
            top: projected.top.max(canvas.top),
            right: projected.right.min(canvas.right),
            bottom: projected.bottom.min(canvas.bottom),
        }
    } else {
        projected
    }
}

/// Geometry for a card stroke drawn entirely inside `card`.
///
/// The returned rectangle is inset by half of the effective width, so a
/// centered stroke covers the card edge without crossing outside it. Very small
/// cards cap the width at half their shorter side to keep the path valid.
pub fn layout_card_stroke(card: Rect, width: f32) -> Option<(Rectangle, f32)> {
    if card.width() <= 0 || card.height() <= 0 || !width.is_finite() || width <= 0.0 {
        return None;
    }
    let limit = card.width().min(card.height()) as f32 / 2.0;
    let width = width.min(limit);
    let half = width / 2.0;
    Some((
        Rectangle::new(
            Point::new(card.left as f32 + half, card.top as f32 + half),
            Size::new(
                (card.width() as f32 - width).max(0.0),
                (card.height() as f32 - width).max(0.0),
            ),
        ),
        width,
    ))
}

fn virtual_to_canvas(win: Rect, geo: &LayoutGeometry, index: usize) -> Rect {
    let canvas = geo.screen_rects[index];
    let scale = geo.scales[index];
    let screen = geo.screen_real_rects[index];
    Rect {
        left: canvas.left + ((win.left - screen.left) as f32 * scale) as i32,
        top: canvas.top + ((win.top - screen.top) as f32 * scale) as i32,
        right: canvas.left + ((win.right - screen.left) as f32 * scale) as i32,
        bottom: canvas.top + ((win.bottom - screen.top) as f32 * scale) as i32,
    }
}

impl LayoutGeometry {
    /// Project relative to the card's screen even if its frame overhangs the edge.
    pub fn screen_point(&self, index: usize, x: f32, y: f32) -> (i32, i32) {
        let canvas = self.screen_rects[index];
        let screen = self.screen_real_rects[index];
        let scale = self.scales[index];
        (
            screen.left + ((x - canvas.left as f32) / scale).round() as i32,
            screen.top + ((y - canvas.top as f32) / scale).round() as i32,
        )
    }
}

/// Map a layout canvas coordinate back to a virtual-screen coordinate.
pub fn canvas_to_screen_with_origin(
    geo: &LayoutGeometry,
    x: f32,
    y: f32,
) -> Option<(usize, i32, i32)> {
    let index = geo
        .screen_rects
        .iter()
        .position(|canvas| canvas.contains(x.floor() as i32, y.floor() as i32))?;
    let (vx, vy) = geo.screen_point(index, x, y);
    Some((index, vx, vy))
}

/// Keep surviving targets in their last valid order. New identities follow
/// in enumeration order until a complete desktop sample arrives.
pub fn layout_front_to_back<'a>(
    windows: &'a [WindowInfo],
    z_order: &[WindowTarget],
) -> Vec<&'a WindowInfo> {
    let mut remaining: std::collections::HashMap<_, _> =
        windows.iter().map(|win| (win.target(), win)).collect();
    let mut ordered = Vec::with_capacity(windows.len());
    for target in z_order {
        if let Some(win) = remaining.remove(target) {
            ordered.push(win);
        }
    }
    if !remaining.is_empty() {
        ordered.extend(
            windows
                .iter()
                .filter_map(|win| remaining.remove(&win.target())),
        );
    }
    ordered
}

pub fn layout_draw_order<'a>(
    windows: &'a [WindowInfo],
    z_order: &[WindowTarget],
) -> Vec<&'a WindowInfo> {
    let mut ordered = layout_front_to_back(windows, z_order);
    ordered.retain(|win| win.state != WindowState::Minimized);
    ordered.reverse();
    ordered
}

/// Alpha for a layout card under a query: matched full, non-matched dimmed.
pub fn layout_dim_alpha(win: &WindowInfo, query: &str) -> u8 {
    if window_matches_query(win, query) {
        255
    } else {
        72
    }
}

/// Layout geometry in canvas coordinates, shifted by the clamped scroll offset.
/// Returns `(geometry, clamped_scroll, max_scroll)`.
pub fn scrolled_layout(
    screens: &[Screen],
    windows: &[WindowInfo],
    direction: LayoutDirection,
    scroll: i32,
    width: f32,
    height: f32,
) -> (LayoutGeometry, i32, i32) {
    let client = Rect {
        right: width as i32,
        bottom: height as i32,
        ..Rect::default()
    };
    let mut geo = layout_geometry(screens, client, direction, 0, 0).unwrap_or(LayoutGeometry {
        axis: LayoutAxis::Horizontal,
        screen_real_rects: vec![],
        screen_rects: vec![],
        scales: vec![],
    });
    let content_bottom = strip::reserve_rows(&mut geo, screens, windows, client);
    let max_scroll = (content_bottom - height as i32).max(0);
    let clamped = scroll.clamp(0, max_scroll);
    if clamped > 0 {
        for r in &mut geo.screen_rects {
            r.top -= clamped;
            r.bottom -= clamped;
        }
    }
    (geo, clamped, max_scroll)
}

/// Width of the layout view scrollbar, matching iced's default scrollable rail.
pub const SCROLLBAR_WIDTH: f32 = 10.0;
/// Corner radius of the rail and thumb, matching iced's default scrollable border.
pub const SCROLLBAR_RADIUS: f32 = 2.0;
/// Minimum thumb height so it stays easy to grab.
pub const SCROLLBAR_MIN_THUMB: f32 = 30.0;

/// Vertical layout scrollbar geometry in canvas coordinates, shared by drawing
/// and hit testing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LayoutScrollbar {
    pub track: Rectangle,
    pub thumb: Rectangle,
    pub max_scroll: i32,
}

impl LayoutScrollbar {
    /// Whether `point` (canvas coordinates) is on the interactive rail.
    pub fn hit(&self, point: Point) -> bool {
        self.track.contains(point)
    }

    /// Grab ratio inside the thumb; pressing the empty rail centers the thumb.
    pub fn grab_at(&self, point: Point) -> f32 {
        if self.thumb.contains(point) {
            ((point.y - self.thumb.y) / self.thumb.height).clamp(0.0, 1.0)
        } else {
            0.5
        }
    }

    /// Absolute scroll offset for a pointer at canvas `y` while dragging with
    /// `grab`. Without thumb travel the current offset is kept (no division).
    pub fn scroll_offset(&self, y: f32, grab: f32, current: i32) -> i32 {
        let travel = self.track.height - self.thumb.height;
        if travel <= 0.0 || self.max_scroll <= 0 {
            return current.clamp(0, self.max_scroll.max(0));
        }
        let ratio = (y - self.track.y - self.thumb.height * grab.clamp(0.0, 1.0)) / travel;
        let offset = (ratio.clamp(0.0, 1.0) * self.max_scroll as f32).round() as i32;
        offset.clamp(0, self.max_scroll)
    }
}

/// Compute the layout vertical scrollbar when the content overflows `max_scroll`.
pub fn layout_scrollbar(
    width: f32,
    height: f32,
    scroll: i32,
    max_scroll: i32,
) -> Option<LayoutScrollbar> {
    if max_scroll <= 0 || width <= 0.0 || height <= 0.0 {
        return None;
    }
    let track = Rectangle::new(
        Point::new((width - SCROLLBAR_WIDTH).max(0.0), 0.0),
        Size::new(SCROLLBAR_WIDTH.min(width), height),
    );
    let content_height = track.height + max_scroll as f32;
    let thumb_height = (track.height * track.height / content_height)
        .clamp(SCROLLBAR_MIN_THUMB.min(track.height), track.height);
    let travel = track.height - thumb_height;
    let clamped = scroll.clamp(0, max_scroll) as f32;
    let thumb_offset = travel * (clamped / max_scroll as f32);
    let thumb = Rectangle::new(
        Point::new(track.x, track.y + thumb_offset),
        Size::new(track.width, thumb_height),
    );
    Some(LayoutScrollbar {
        track,
        thumb,
        max_scroll,
    })
}

pub fn hit_test<'a>(
    geo: &LayoutGeometry,
    ordered: impl DoubleEndedIterator<Item = &'a WindowInfo>,
    x: f32,
    y: f32,
) -> Option<usize> {
    for win in ordered.rev() {
        if win.state == WindowState::Minimized || win.screen >= geo.screen_rects.len() {
            continue;
        }
        let card = layout_card_rect(win, geo);
        if card.width() <= 0 || card.height() <= 0 {
            continue;
        }
        if x >= card.left as f32
            && x < card.right as f32
            && y >= card.top as f32
            && y < card.bottom as f32
        {
            return Some(win.hwnd);
        }
    }
    None
}

#[cfg(test)]
mod tests;
