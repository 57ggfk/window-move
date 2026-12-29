#![forbid(unsafe_code)]

pub(crate) mod strip;
use crate::model::{Rect, Screen, WindowInfo, WindowState};
use crate::search::window_matches_query;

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
    virtual_to_canvas(win.rect, geo, index)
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

pub fn layout_draw_order<'a>(
    windows: &'a [WindowInfo],
    query: &str,
    selected: Option<usize>,
) -> Vec<&'a WindowInfo> {
    let mut ordered: Vec<_> = windows
        .iter()
        .filter(|win| win.state != WindowState::Minimized)
        .collect();
    ordered.sort_by_key(|w| window_matches_query(w, query));
    if let Some(selected) = selected {
        ordered.sort_by_key(|window| window.hwnd == selected);
    }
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
