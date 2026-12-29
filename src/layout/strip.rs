use super::{
    canvas_to_screen_with_origin, layout_geometry, LayoutAxis, LayoutDirection, LayoutGeometry,
};
use crate::model::{Rect, Screen, WindowInfo, WindowState};
use std::collections::HashMap;

pub(crate) const HEIGHT: i32 = 38;
pub(crate) const LABEL: i32 = 94;
pub(crate) const SLOT: i32 = 32;
const MORE: i32 = 40;
const GAP: i32 = 4;

// Reserve space only under occupied monitors. In a staggered virtual desktop,
// only monitors below and horizontally overlapping a row need to move down.
pub(super) fn reserve_rows(
    geo: &mut LayoutGeometry,
    screens: &[Screen],
    windows: &[WindowInfo],
    client: Rect,
) -> i32 {
    let mut occupied = vec![false; screens.len()];
    for win in windows {
        if win.state == WindowState::Minimized && win.screen < screens.len() {
            occupied[win.screen] = true;
        }
    }
    if !occupied.contains(&true) {
        return geo.screen_rects.iter().map(|r| r.bottom).max().unwrap_or(0);
    }
    if geo.axis == LayoutAxis::Horizontal {
        if geo
            .screen_rects
            .iter()
            .enumerate()
            .any(|(i, rect)| occupied[i] && rect.bottom + GAP + HEIGHT > client.bottom)
        {
            let reduced = Rect {
                bottom: client.bottom - GAP - HEIGHT,
                ..client
            };
            *geo = layout_geometry(screens, reduced, LayoutDirection::Auto, 0, 0).unwrap();
        }
        if geo
            .screen_rects
            .iter()
            .any(|rect| rect.width() < LABEL + SLOT + MORE || rect.height() < HEIGHT * 2)
        {
            *geo = layout_geometry(screens, client, LayoutDirection::Portrait, 0, 0).unwrap();
        }
    }
    let mut order: Vec<_> = (0..screens.len()).collect();
    order.sort_by_key(|&i| geo.screen_rects[i].top);
    let mut placed = Vec::<Rect>::new();
    for i in order {
        let rect = &mut geo.screen_rects[i];
        for above in &placed {
            if rect.left < above.right && rect.right > above.left && rect.top < above.bottom {
                rect.bottom += above.bottom - rect.top;
                rect.top = above.bottom;
            }
        }
        let extra = if occupied[i] { GAP + HEIGHT + GAP } else { 0 };
        placed.push(Rect {
            bottom: rect.bottom + extra,
            ..*rect
        });
    }
    placed.iter().map(|r| r.bottom).max().unwrap_or(0)
}

#[derive(Clone, Debug)]
pub(crate) struct Strip {
    pub screen: usize,
    pub bounds: Rect,
    pub items: Vec<usize>,
    pub first: usize,
    pub overflow: usize,
}

#[derive(Debug, PartialEq)]
pub(crate) struct DropTarget {
    pub screen: usize,
    /// Canvas drops restore at this virtual point. Row drops stay minimized.
    pub point: Option<(i32, i32)>,
}

impl Strip {
    pub fn visible(&self) -> &[usize] {
        &self.items[self.first..self.first + self.items.len() - self.overflow]
    }

    pub fn hit(&self, x: i32, y: i32) -> Option<usize> {
        let start = self.bounds.left + LABEL;
        if !self.bounds.contains(x, y) || x < start {
            return None;
        }
        self.visible().get(((x - start) / SLOT) as usize).copied()
    }
}

impl LayoutGeometry {
    pub fn strips(
        &self,
        windows: &[WindowInfo],
        offsets: &HashMap<usize, usize>,
        dragging: bool,
    ) -> Vec<Strip> {
        let mut rows = Vec::new();
        for (screen, rect) in self.screen_rects.iter().enumerate() {
            let items: Vec<_> = windows
                .iter()
                .enumerate()
                .filter(|(_, w)| w.state == WindowState::Minimized && w.screen == screen)
                .map(|(i, _)| i)
                .collect();
            if items.is_empty() && !dragging {
                continue;
            }
            // Empty targets use a temporary overlay so the drop cannot shift
            // other screens or change the inverse point transform mid-drag.
            let top = if items.is_empty() {
                rect.bottom - HEIGHT
            } else {
                rect.bottom + GAP
            };
            let available = rect.width() - LABEL;
            let capacity = if items.len() > (available.max(0) / SLOT) as usize {
                ((available - MORE) / SLOT).max(1) as usize
            } else {
                items.len()
            };
            let overflow = items.len().saturating_sub(capacity);
            rows.push(Strip {
                screen,
                bounds: Rect {
                    top,
                    bottom: top + HEIGHT,
                    ..*rect
                },
                items,
                first: offsets
                    .get(&screen)
                    .copied()
                    .unwrap_or_default()
                    .min(overflow),
                overflow,
            });
        }
        rows
    }

    pub fn minimized_drop(
        &self,
        rows: &[Strip],
        source: usize,
        x: f32,
        y: f32,
    ) -> Option<DropTarget> {
        for row in rows {
            if row.bounds.contains(x.floor() as i32, y.floor() as i32) {
                return (row.screen != source).then_some(DropTarget {
                    screen: row.screen,
                    point: None,
                });
            }
        }
        canvas_to_screen_with_origin(self, x, y).map(|(screen, x, y)| DropTarget {
            screen,
            point: Some((x, y)),
        })
    }
}
