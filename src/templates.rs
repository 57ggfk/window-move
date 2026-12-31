//! Pure layout-template geometry and deterministic window selection.
#![forbid(unsafe_code)]

use crate::model::{
    is_offscreen, Rect, Screen, WindowInfo, WindowPlacement, WindowState, WindowTarget,
};

pub const MIN_TEMPLATE_SIZE: i32 = 160;
const WORK_AREA_INSET: i32 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayoutTemplate {
    LeftHalf,
    RightHalf,
    QuadrantTopLeft,
    QuadrantTopRight,
    QuadrantBottomLeft,
    QuadrantBottomRight,
    Center,
    Cascade,
    Stack,
    Tile,
    TileHorizontal,
    TileVertical,
}

impl LayoutTemplate {
    pub const ALL: [Self; 12] = [
        Self::LeftHalf,
        Self::RightHalf,
        Self::QuadrantTopLeft,
        Self::QuadrantTopRight,
        Self::QuadrantBottomLeft,
        Self::QuadrantBottomRight,
        Self::Center,
        Self::Cascade,
        Self::Stack,
        Self::Tile,
        Self::TileHorizontal,
        Self::TileVertical,
    ];

    pub fn is_arrangement(self) -> bool {
        matches!(
            self,
            Self::Cascade | Self::Stack | Self::Tile | Self::TileHorizontal | Self::TileVertical
        )
    }

    pub fn label_key(self) -> &'static str {
        match self {
            Self::LeftHalf => "template_left_half",
            Self::RightHalf => "template_right_half",
            Self::QuadrantTopLeft => "template_quadrant_top_left",
            Self::QuadrantTopRight => "template_quadrant_top_right",
            Self::QuadrantBottomLeft => "template_quadrant_bottom_left",
            Self::QuadrantBottomRight => "template_quadrant_bottom_right",
            Self::Center => "template_center",
            Self::Cascade => "template_cascade",
            Self::Stack => "template_stack",
            Self::Tile => "template_tile",
            Self::TileHorizontal => "template_tile_horizontal",
            Self::TileVertical => "template_tile_vertical",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TemplatesError {
    ScreenTooSmall,
    WindowNotNormal,
    TooFewWindows,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArrangeMode {
    CurrentScreen,
    Selected,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArrangeSkipReason {
    Minimized,
    Maximized,
    Topmost,
    Offscreen,
    InvalidBounds,
    Missing,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArrangeSkipped {
    pub hwnd: usize,
    pub title: String,
    pub reason: ArrangeSkipReason,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ArrangePlan {
    pub mode: ArrangeMode,
    pub template: LayoutTemplate,
    pub screen: usize,
    pub destination: Screen,
    pub participants: Vec<WindowInfo>,
    pub skipped: Vec<ArrangeSkipped>,
    pub rects: Vec<Rect>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArrangeError {
    InvalidTarget,
    InvalidScreen,
    TooFewWindows,
    ScreenTooSmall,
}

/// Keep the template margin inside the monitor's usable desktop area.
pub fn work_area(screen: &Screen) -> Rect {
    let rect = screen.work_rect.unwrap_or(screen.rect);
    let inset = WORK_AREA_INSET.min(rect.width() / 4).min(rect.height() / 4);
    Rect {
        left: rect.left + inset,
        top: rect.top + inset,
        right: rect.right - inset,
        bottom: rect.bottom - inset,
    }
}

fn usable(area: Rect) -> bool {
    area.width() >= MIN_TEMPLATE_SIZE && area.height() >= MIN_TEMPLATE_SIZE
}

/// Resolve the live window placement by monitor identity, even after reordering.
pub fn target_screen_index(screens: &[Screen], monitor: usize) -> Option<usize> {
    screens.iter().position(|screen| screen.monitor == monitor)
}

/// Select windows eligible for a quick arrangement on `screen_index`.
/// The selected window is always first when present; the rest follow hwnd order.
#[cfg(test)]
pub fn select_arrange_windows(
    windows: &[WindowInfo],
    screens: &[Screen],
    screen_index: usize,
    selected_hwnd: Option<usize>,
) -> Vec<usize> {
    let Some(screen) = screens.get(screen_index) else {
        return Vec::new();
    };
    let mut candidates: Vec<&WindowInfo> = windows
        .iter()
        .filter(|win| {
            win.state == WindowState::Normal
                && !win.topmost
                && win.screen == screen_index
                && win.rect.width() > 1
                && win.rect.height() > 1
                && !is_offscreen(&win.rect, screens)
                && screen.rect.intersects(&win.rect)
        })
        .collect();
    candidates.sort_by_key(|win| win.hwnd);
    let mut indices: Vec<usize> = Vec::new();
    if let Some(hwnd) = selected_hwnd {
        if let Some(pos) = candidates.iter().position(|win| win.hwnd == hwnd) {
            let win = candidates.remove(pos);
            indices.push(
                windows
                    .iter()
                    .position(|item| item.hwnd == win.hwnd)
                    .unwrap_or(0),
            );
        }
    }
    for win in candidates {
        if let Some(index) = windows.iter().position(|item| item.hwnd == win.hwnd) {
            indices.push(index);
        }
    }
    indices
}

fn arrangement_skip_reason(
    win: &WindowInfo,
    screens: &[Screen],
    screen: &Screen,
    require_on_target: bool,
) -> Option<ArrangeSkipReason> {
    match win.state {
        WindowState::Minimized => return Some(ArrangeSkipReason::Minimized),
        WindowState::Maximized => return Some(ArrangeSkipReason::Maximized),
        WindowState::Normal => {}
    }
    if win.topmost {
        return Some(ArrangeSkipReason::Topmost);
    }
    if win.rect.width() <= 1 || win.rect.height() <= 1 {
        return Some(ArrangeSkipReason::InvalidBounds);
    }
    if is_offscreen(&win.rect, screens) || (require_on_target && !screen.rect.intersects(&win.rect))
    {
        return Some(ArrangeSkipReason::Offscreen);
    }
    None
}

/// Build a preview in selection order. The caller supplies the current resize
/// capability of each eligible window, independent of the screen geometry.
pub fn plan_arrangement(
    windows: &[WindowInfo],
    screens: &[Screen],
    mode: ArrangeMode,
    template: LayoutTemplate,
    target_hwnd: Option<usize>,
    selected_handles: &[usize],
    target_screen: Option<usize>,
    can_resize: impl Fn(usize) -> bool,
) -> Result<ArrangePlan, ArrangeError> {
    if !template.is_arrangement() {
        return Err(ArrangeError::TooFewWindows);
    }
    let mut ordered: Vec<&WindowInfo> = Vec::new();
    let screen_index = match mode {
        ArrangeMode::CurrentScreen => {
            let target = target_hwnd
                .and_then(|hwnd| windows.iter().find(|win| win.hwnd == hwnd))
                .ok_or(ArrangeError::InvalidTarget)?;
            let screen_index = target.screen;
            if screen_index >= screens.len() {
                return Err(ArrangeError::InvalidScreen);
            }
            ordered.push(target);
            let mut rest: Vec<&WindowInfo> = windows
                .iter()
                .filter(|win| win.screen == screen_index && win.hwnd != target.hwnd)
                .collect();
            rest.sort_by_key(|win| win.hwnd);
            ordered.extend(rest);
            screen_index
        }
        ArrangeMode::Selected => {
            if selected_handles.len() < 2 {
                return Err(ArrangeError::TooFewWindows);
            }
            let screen_index = match target_screen {
                Some(index) if index < screens.len() => index,
                Some(_) => return Err(ArrangeError::InvalidScreen),
                None => target_hwnd
                    .and_then(|hwnd| windows.iter().find(|win| win.hwnd == hwnd))
                    .or_else(|| {
                        selected_handles
                            .iter()
                            .find_map(|hwnd| windows.iter().find(|win| win.hwnd == *hwnd))
                    })
                    .map(|win| win.screen)
                    .ok_or(ArrangeError::InvalidTarget)?,
            };
            if screen_index >= screens.len() {
                return Err(ArrangeError::InvalidScreen);
            }
            for hwnd in selected_handles {
                if let Some(win) = windows.iter().find(|win| win.hwnd == *hwnd) {
                    ordered.push(win);
                }
            }
            screen_index
        }
    };
    let screen = &screens[screen_index];
    let mut eligible = Vec::new();
    let mut skipped = Vec::new();
    let require_on_target = mode == ArrangeMode::CurrentScreen;
    if mode == ArrangeMode::Selected {
        for hwnd in selected_handles {
            if !windows.iter().any(|win| win.hwnd == *hwnd) {
                skipped.push(ArrangeSkipped {
                    hwnd: *hwnd,
                    title: format!("#{hwnd}"),
                    reason: ArrangeSkipReason::Missing,
                });
            }
        }
    }
    for win in ordered {
        match arrangement_skip_reason(win, screens, screen, require_on_target) {
            Some(reason) => skipped.push(ArrangeSkipped {
                hwnd: win.hwnd,
                title: win.title.clone(),
                reason,
            }),
            None => eligible.push(win.clone()),
        }
    }
    if eligible.len() < 2 {
        return Err(ArrangeError::TooFewWindows);
    }
    let originals: Vec<_> = eligible.iter().map(|win| win.rect).collect();
    let mut rects =
        plan_arrange(template, screen, &originals).map_err(|_| ArrangeError::ScreenTooSmall)?;
    if template != LayoutTemplate::Cascade {
        for (rect, window) in rects.iter_mut().zip(&eligible) {
            if !can_resize(window.hwnd) {
                rect.right = rect.left + window.rect.width();
                rect.bottom = rect.top + window.rect.height();
            }
        }
    }
    Ok(ArrangePlan {
        mode,
        template,
        screen: screen_index,
        destination: screen.clone(),
        participants: eligible,
        skipped,
        rects,
    })
}

/// Plan a single-window template on `screen`, preserving the window's size
/// except when centering an oversized window.
pub fn plan_single(
    template: LayoutTemplate,
    screen: &Screen,
    current: WindowPlacement,
) -> Result<Rect, TemplatesError> {
    if template.is_arrangement() {
        return Err(TemplatesError::TooFewWindows);
    }
    if current.state != WindowState::Normal
        || current.rect.width() <= 1
        || current.rect.height() <= 1
    {
        return Err(TemplatesError::WindowNotNormal);
    }
    let area = work_area(screen);
    if !usable(area) {
        return Err(TemplatesError::ScreenTooSmall);
    }
    let half_w = area.width() / 2;
    let half_h = area.height() / 2;
    let (slot_left, slot_top, slot_w, slot_h) = match template {
        LayoutTemplate::LeftHalf => (area.left, area.top, half_w, area.height()),
        LayoutTemplate::RightHalf => (
            area.left + half_w,
            area.top,
            area.right - (area.left + half_w),
            area.height(),
        ),
        LayoutTemplate::QuadrantTopLeft => (area.left, area.top, half_w, half_h),
        LayoutTemplate::QuadrantTopRight => (
            area.left + half_w,
            area.top,
            area.right - (area.left + half_w),
            half_h,
        ),
        LayoutTemplate::QuadrantBottomLeft => (
            area.left,
            area.top + half_h,
            half_w,
            area.bottom - (area.top + half_h),
        ),
        LayoutTemplate::QuadrantBottomRight => (
            area.left + half_w,
            area.top + half_h,
            area.right - (area.left + half_w),
            area.bottom - (area.top + half_h),
        ),
        LayoutTemplate::Center => (area.left, area.top, area.width(), area.height()),
        _ => unreachable!(),
    };
    let (width, height) = if template == LayoutTemplate::Center {
        (
            current.rect.width().min(slot_w),
            current.rect.height().min(slot_h),
        )
    } else {
        (
            current
                .rect
                .width()
                .min(slot_w)
                .max(MIN_TEMPLATE_SIZE.min(slot_w)),
            current
                .rect
                .height()
                .min(slot_h)
                .max(MIN_TEMPLATE_SIZE.min(slot_h)),
        )
    };
    let left = if template == LayoutTemplate::Center {
        slot_left + (slot_w - width) / 2
    } else if template == LayoutTemplate::RightHalf
        || template == LayoutTemplate::QuadrantTopRight
        || template == LayoutTemplate::QuadrantBottomRight
    {
        slot_left + slot_w - width
    } else {
        slot_left
    };
    let top = if template == LayoutTemplate::Center {
        slot_top + (slot_h - height) / 2
    } else if template == LayoutTemplate::QuadrantBottomLeft
        || template == LayoutTemplate::QuadrantBottomRight
    {
        slot_top + slot_h - height
    } else {
        slot_top + (slot_h - height) / 2
    };
    Ok(Rect {
        left,
        top,
        right: left + width,
        bottom: top + height,
    })
}

/// Compute cell origins in virtual-screen pixels. Only the stride is constrained
/// by the work area. Windows keep their requested size past its right/bottom edge.
fn plan_arrange(
    template: LayoutTemplate,
    screen: &Screen,
    originals: &[Rect],
) -> Result<Vec<Rect>, TemplatesError> {
    let count = originals.len();
    if count < 2 || !template.is_arrangement() {
        return Err(TemplatesError::TooFewWindows);
    }
    let area = work_area(screen);
    if area.width() <= 0 || area.height() <= 0 {
        return Err(TemplatesError::ScreenTooSmall);
    }
    if template == LayoutTemplate::Cascade {
        let caption = (32 * screen.dpi.max(96) / 96) as i32;
        let step = caption.min(area.width().min(area.height()) / count as i32);
        return Ok(originals
            .iter()
            .enumerate()
            .map(|(index, original)| {
                let offset = index as i32 * step;
                let left = area.left + offset;
                let top = area.top + offset;
                Rect {
                    left,
                    top,
                    right: left + original.width(),
                    bottom: top + original.height(),
                }
            })
            .collect());
    }

    let short = count.isqrt();
    let long = count.div_ceil(short);
    let (columns, rows) = match template {
        LayoutTemplate::Stack => (short, long),
        LayoutTemplate::Tile => (long, short),
        LayoutTemplate::TileHorizontal => (1, count),
        LayoutTemplate::TileVertical => (count, 1),
        _ => unreachable!(),
    };
    let stride_x = area.width() / columns as i32;
    let stride_y = area.height() / rows as i32;
    let width = stride_x.max(MIN_TEMPLATE_SIZE);
    let height = stride_y.max(MIN_TEMPLATE_SIZE);
    Ok((0..count)
        .map(|index| {
            let (column, row) = if template == LayoutTemplate::Stack {
                (index / rows, index % rows)
            } else {
                (index % columns, index / columns)
            };
            let left = area.left + column as i32 * stride_x;
            let top = area.top + row as i32 * stride_y;
            Rect {
                left,
                top,
                right: left + width,
                bottom: top + height,
            }
        })
        .collect())
}

/// A single undo record covering either one move or one template/arrangement.
#[derive(Clone)]
pub struct UndoBatch {
    pub entries: Vec<(WindowTarget, crate::win32::WindowPosition)>,
}

impl UndoBatch {
    pub fn single(position: crate::win32::WindowPosition) -> Self {
        Self {
            entries: vec![(position.target, position)],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture_screen(left: i32, top: i32, width: i32, height: i32) -> Screen {
        Screen {
            monitor: 1,
            rect: Rect {
                left,
                top,
                right: left + width,
                bottom: top + height,
            },
            primary: true,
            work_rect: None,
            dpi: 96,
        }
    }

    fn win(hwnd: usize, screen: usize, rect: Rect) -> WindowInfo {
        WindowInfo {
            hwnd,
            pid: 100,
            title: format!("Fixture {hwnd}"),
            program: "fixture".into(),
            screen,
            rect,
            state: WindowState::Normal,
            topmost: false,
        }
    }

    #[test]
    fn single_templates_tile_the_work_area_without_overlap_or_overflow() {
        let screen = fixture_screen(-1920, 100, 1920, 1080);
        let area = work_area(&screen);
        let current = WindowPlacement {
            rect: Rect {
                left: 20,
                top: 30,
                right: 420,
                bottom: 330,
            },
            monitor: screen.monitor,
            state: WindowState::Normal,
            topmost: false,
        };
        let left = plan_single(LayoutTemplate::LeftHalf, &screen, current).unwrap();
        let right = plan_single(LayoutTemplate::RightHalf, &screen, current).unwrap();
        assert_eq!(left.width(), current.rect.width());
        assert_eq!(left.height(), current.rect.height());
        assert_eq!(right.width(), current.rect.width());
        assert_eq!(left.left, area.left);
        assert_eq!(
            right.right,
            area.right - (area.width() - current.rect.width()) % 2
        );
        assert!(left.right <= area.left + area.width() / 2);
        assert!(right.left >= area.left + area.width() / 2);
        assert_eq!(left.top + left.height() / 2, area.top + area.height() / 2);
        assert_eq!(right.top + right.height() / 2, area.top + area.height() / 2);

        let q1 = plan_single(LayoutTemplate::QuadrantTopLeft, &screen, current).unwrap();
        let q2 = plan_single(LayoutTemplate::QuadrantTopRight, &screen, current).unwrap();
        let q3 = plan_single(LayoutTemplate::QuadrantBottomLeft, &screen, current).unwrap();
        let q4 = plan_single(LayoutTemplate::QuadrantBottomRight, &screen, current).unwrap();
        assert!(q1.right <= area.left + area.width() / 2);
        assert!(q2.left >= area.left + area.width() / 2);
        assert!(q1.bottom <= area.top + area.height() / 2);
        assert!(q3.top >= area.top + area.height() / 2);
        assert_eq!(
            q4.right,
            area.right - (area.width() - current.rect.width()) % 2
        );
        assert_eq!(
            q4.bottom,
            area.bottom - (area.height() - current.rect.height()) % 2
        );
        for rect in [left, right, q1, q2, q3, q4] {
            assert!(rect.left >= area.left && rect.right <= area.right);
            assert!(rect.top >= area.top && rect.bottom <= area.bottom);
            assert!(rect.width() >= MIN_TEMPLATE_SIZE && rect.height() >= MIN_TEMPLATE_SIZE);
        }

        let center = plan_single(LayoutTemplate::Center, &screen, current).unwrap();
        assert_eq!(center.width(), current.rect.width());
        assert_eq!(center.height(), current.rect.height());
        assert_eq!(center.left + center.right, area.left + area.right);
        assert_eq!(center.top + center.bottom, area.top + area.bottom);
    }

    #[test]
    fn center_clamps_oversized_windows_and_rejects_invalid_input() {
        let screen = fixture_screen(0, 0, 800, 600);
        let huge = Rect {
            left: -100,
            top: -100,
            right: 2000,
            bottom: 2000,
        };
        let huge_placement = WindowPlacement {
            rect: huge,
            monitor: screen.monitor,
            state: WindowState::Normal,
            topmost: false,
        };
        let small_screen = fixture_screen(0, 0, 100, 100);
        let center = plan_single(LayoutTemplate::Center, &screen, huge_placement).unwrap();
        let area = work_area(&screen);
        assert_eq!(center.width(), area.width());
        assert_eq!(center.height(), area.height());
        assert_eq!(
            plan_single(LayoutTemplate::Cascade, &screen, huge_placement),
            Err(TemplatesError::TooFewWindows)
        );
        assert_eq!(
            plan_single(
                LayoutTemplate::LeftHalf,
                &screen,
                WindowPlacement {
                    rect: Rect::default(),
                    monitor: screen.monitor,
                    state: WindowState::Normal,
                    topmost: false,
                }
            ),
            Err(TemplatesError::WindowNotNormal)
        );
        assert_eq!(
            plan_single(LayoutTemplate::LeftHalf, &small_screen, huge_placement),
            Err(TemplatesError::ScreenTooSmall)
        );
    }

    #[test]
    fn arrange_cascade_keeps_original_sizes_even_when_partially_offscreen() {
        let mut screen = fixture_screen(-1200, -60, 1200, 800);
        screen.dpi = 144;
        screen.work_rect = Some(Rect {
            left: -1140,
            top: -20,
            right: 0,
            bottom: 740,
        });
        let originals = [
            Rect {
                left: 0,
                top: 0,
                right: 120,
                bottom: 75,
            },
            Rect {
                left: -800,
                top: -20,
                right: 900,
                bottom: 920,
            },
        ];
        let planned = plan_arrange(LayoutTemplate::Cascade, &screen, &originals).unwrap();
        for (rect, before) in planned.iter().zip(originals) {
            assert_eq!(
                (rect.width(), rect.height()),
                (before.width(), before.height())
            );
        }
        assert_eq!((planned[0].left, planned[0].top), (-1132, -12));
        assert_eq!((planned[1].left, planned[1].top), (-1084, 36));
        assert!(planned[1].right > screen.rect.right && planned[1].bottom > screen.rect.bottom);
    }

    #[test]
    fn arrange_six_window_grids_have_uniform_cells_and_win7_orientation() {
        let screen = fixture_screen(0, 0, 1921, 1081);
        for (template, cols, rows) in [(LayoutTemplate::Stack, 2, 3), (LayoutTemplate::Tile, 3, 2)]
        {
            let planned = plan_arrange(template, &screen, &[screen.rect; 6]).unwrap();
            let area = work_area(&screen);
            let cell = (area.width() / cols, area.height() / rows);
            for rect in &planned {
                assert_eq!((rect.width(), rect.height()), cell);
            }
            assert_eq!(
                planned[1].left == planned[0].left,
                template == LayoutTemplate::Stack
            );
            assert_eq!(
                planned[1].top == planned[0].top,
                template == LayoutTemplate::Tile
            );
            assert_eq!(planned[5].left, area.left + (cols - 1) * cell.0);
            assert_eq!(planned[5].top, area.top + (rows - 1) * cell.1);
        }
    }

    #[test]
    fn arrange_plans_fit_when_space_allows_and_are_deterministic() {
        let screen = fixture_screen(0, 0, 1920, 1080);
        let originals: Vec<Rect> = (0..6)
            .map(|index| Rect {
                left: 40 + index as i32 * 10,
                top: 40,
                right: 340 + index as i32 * 10,
                bottom: 240,
            })
            .collect();
        let area = work_area(&screen);
        for template in [
            LayoutTemplate::Cascade,
            LayoutTemplate::Stack,
            LayoutTemplate::Tile,
        ] {
            for count in 2..=6 {
                let planned = plan_arrange(template, &screen, &originals[..count]).unwrap();
                assert_eq!(planned.len(), count);
                for rect in &planned {
                    assert!(rect.left >= area.left && rect.right <= area.right);
                    assert!(rect.top >= area.top && rect.bottom <= area.bottom);
                    assert!(rect.width() >= MIN_TEMPLATE_SIZE);
                    assert!(rect.height() >= MIN_TEMPLATE_SIZE);
                }
                assert_eq!(
                    planned,
                    plan_arrange(template, &screen, &originals[..count]).unwrap()
                );
            }
        }
        let stack = plan_arrange(LayoutTemplate::Stack, &screen, &originals[..3]).unwrap();
        assert_eq!(stack[0].left, area.left);
        assert_eq!(stack[2].bottom, area.bottom - area.height() % 3);
        assert_eq!(stack[0].bottom, stack[1].top);
        let tile = plan_arrange(LayoutTemplate::Tile, &screen, &originals[..2]).unwrap();
        assert_eq!(tile[0].right, tile[1].left);
        let cascade = plan_arrange(LayoutTemplate::Cascade, &screen, &originals[..3]).unwrap();
        assert!(cascade[0].left < cascade[1].left && cascade[1].left < cascade[2].left);
        assert!(cascade[0].top < cascade[1].top && cascade[1].top < cascade[2].top);
        assert_eq!(cascade[0].width(), originals[0].width());
        assert_eq!(
            plan_arrange(LayoutTemplate::Tile, &screen, &originals[..1]),
            Err(TemplatesError::TooFewWindows)
        );
        assert_eq!(
            plan_arrange(LayoutTemplate::LeftHalf, &screen, &originals[..2]),
            Err(TemplatesError::TooFewWindows)
        );
    }

    #[test]
    fn arrange_selection_is_stable_and_excludes_ineligible_windows() {
        let screens = [
            fixture_screen(0, 0, 1920, 1080),
            fixture_screen(1920, 0, 1920, 1080),
        ];
        let rect = Rect {
            left: 20,
            top: 20,
            right: 320,
            bottom: 220,
        };
        let mut windows = vec![
            win(7, 0, rect),
            win(9, 0, rect),
            win(5, 0, rect),
            win(3, 0, rect),
            win(11, 0, rect),
            win(13, 0, rect),
            win(15, 0, rect),
            win(17, 1, rect),
        ];
        windows[1].state = WindowState::Minimized;
        windows[2].topmost = true;
        windows[3].rect = Rect {
            left: 5000,
            top: 20,
            right: 5300,
            bottom: 220,
        };
        let selected = select_arrange_windows(&windows, &screens, 0, None);
        assert_eq!(
            selected
                .iter()
                .map(|&i| windows[i].hwnd)
                .collect::<Vec<_>>(),
            vec![7, 11, 13, 15]
        );
        let with_selection = select_arrange_windows(&windows, &screens, 0, Some(13));
        assert_eq!(
            with_selection
                .iter()
                .map(|&i| windows[i].hwnd)
                .collect::<Vec<_>>(),
            vec![13, 7, 11, 15]
        );
        assert!(selected.iter().all(|&index| windows[index].hwnd != 9));
        assert!(selected.iter().all(|&index| windows[index].hwnd != 5));
        assert!(selected.iter().all(|&index| windows[index].hwnd != 3));
        assert!(selected.iter().all(|&index| windows[index].hwnd != 17));
        assert_eq!(
            select_arrange_windows(&windows, &screens, 5, None),
            Vec::<usize>::new()
        );
    }

    #[test]
    fn target_screen_follows_selection() {
        let mut negative = fixture_screen(-1600, -200, 1600, 1100);
        negative.monitor = 42;
        negative.primary = false;
        negative.work_rect = Some(Rect {
            left: -1540,
            top: -160,
            right: 0,
            bottom: 850,
        });
        let mut screens = [fixture_screen(0, 0, 1920, 1080), negative];
        assert_eq!(target_screen_index(&screens, 42), Some(1));
        screens.swap(0, 1);
        assert_eq!(target_screen_index(&screens, 42), Some(0));
        assert_eq!(target_screen_index(&screens[1..], 42), None);
        let screen = &screens[0];
        let current = WindowPlacement {
            rect: screen.rect,
            monitor: 42,
            state: WindowState::Normal,
            topmost: false,
        };
        let area = Rect {
            left: -1532,
            top: -152,
            right: -8,
            bottom: 842,
        };
        assert_eq!(work_area(screen), area);
        for template in LayoutTemplate::ALL {
            let rects = if template.is_arrangement() {
                plan_arrange(template, screen, &[current.rect; 3]).unwrap()
            } else {
                vec![plan_single(template, screen, current).unwrap()]
            };
            for rect in rects {
                if template == LayoutTemplate::Cascade {
                    assert!(area.contains(rect.left, rect.top));
                    assert_eq!(rect.width(), current.rect.width());
                    assert_eq!(rect.height(), current.rect.height());
                    continue;
                }
                assert!(
                    rect.left >= area.left
                        && rect.top >= area.top
                        && rect.right <= area.right
                        && rect.bottom <= area.bottom,
                    "{template:?} {rect:?}"
                );
            }
        }
    }

    #[test]
    fn arrangement_plan_keeps_more_than_six_windows_and_reports_skips() {
        let screen = fixture_screen(0, 0, 1920, 1080);
        let rect = Rect {
            left: 100,
            top: 100,
            right: 500,
            bottom: 400,
        };
        let mut windows: Vec<WindowInfo> = (1..=8).map(|hwnd| win(hwnd, 0, rect)).collect();
        windows.push(win(20, 0, rect));
        windows.last_mut().unwrap().state = WindowState::Minimized;
        windows.push(win(21, 0, rect));
        windows.last_mut().unwrap().state = WindowState::Maximized;
        windows.push(win(22, 0, rect));
        windows.last_mut().unwrap().topmost = true;
        windows.push(win(
            23,
            0,
            Rect {
                left: 5000,
                top: 100,
                right: 5400,
                bottom: 400,
            },
        ));

        let plan = plan_arrangement(
            &windows,
            std::slice::from_ref(&screen),
            ArrangeMode::CurrentScreen,
            LayoutTemplate::Cascade,
            Some(5),
            &[],
            None,
            |_| true,
        )
        .unwrap();
        assert_eq!(plan.screen, 0);
        assert_eq!(plan.participants.len(), 8);
        assert_eq!(plan.participants[0].hwnd, 5);
        assert_eq!(plan.rects.len(), 8);
        let area = work_area(&screen);
        for rect in &plan.rects {
            assert!(rect.left >= area.left && rect.right <= area.right);
            assert!(rect.top >= area.top && rect.bottom <= area.bottom);
        }
        let reasons: Vec<(usize, ArrangeSkipReason)> = plan
            .skipped
            .iter()
            .map(|item| (item.hwnd, item.reason))
            .collect();
        assert!(reasons.contains(&(20, ArrangeSkipReason::Minimized)));
        assert!(reasons.contains(&(21, ArrangeSkipReason::Maximized)));
        assert!(reasons.contains(&(22, ArrangeSkipReason::Topmost)));
        assert!(reasons.contains(&(23, ArrangeSkipReason::Offscreen)));
    }

    #[test]
    fn arrangement_plan_selected_windows_can_target_another_screen() {
        let mut screens = [
            fixture_screen(0, 0, 960, 640),
            fixture_screen(960, 0, 960, 640),
        ];
        screens[1].monitor = 2;
        let rect = Rect {
            left: 40,
            top: 40,
            right: 440,
            bottom: 340,
        };
        let mut windows = vec![
            win(1, 0, rect),
            win(
                2,
                1,
                Rect {
                    left: 1000,
                    top: 40,
                    right: 1400,
                    bottom: 340,
                },
            ),
            win(3, 0, rect),
        ];
        windows[2].state = WindowState::Minimized;

        let plan = plan_arrangement(
            &windows,
            &screens,
            ArrangeMode::Selected,
            LayoutTemplate::Stack,
            Some(1),
            &[1, 2, 3],
            Some(1),
            |_| true,
        )
        .unwrap();
        assert_eq!(plan.screen, 1);
        assert_eq!(
            plan.participants
                .iter()
                .map(|window| window.hwnd)
                .collect::<Vec<_>>(),
            vec![1, 2]
        );
        assert_eq!(plan.skipped.len(), 1);
        assert_eq!(plan.skipped[0].hwnd, 3);
        assert_eq!(plan.skipped[0].reason, ArrangeSkipReason::Minimized);
        let area = work_area(&screens[1]);
        for rect in &plan.rects {
            assert!(rect.left >= area.left && rect.right <= area.right);
            assert!(rect.top >= area.top && rect.bottom <= area.bottom);
        }

        let default_target = plan_arrangement(
            &windows,
            &screens,
            ArrangeMode::Selected,
            LayoutTemplate::Stack,
            Some(1),
            &[1, 2, 3],
            None,
            |_| true,
        )
        .unwrap();
        assert_eq!(default_target.screen, 0);
    }

    #[test]
    fn arrangement_plan_keeps_all_eligible_windows_on_a_crowded_screen() {
        let screen = fixture_screen(0, 0, 1920, 1080);
        let rect = Rect {
            left: 100,
            top: 100,
            right: 500,
            bottom: 400,
        };
        let windows: Vec<WindowInfo> = (1..=8).map(|hwnd| win(hwnd, 0, rect)).collect();
        let plan = plan_arrangement(
            &windows,
            std::slice::from_ref(&screen),
            ArrangeMode::CurrentScreen,
            LayoutTemplate::Stack,
            Some(1),
            &[],
            None,
            |_| true,
        )
        .unwrap();
        assert_eq!(plan.participants.len(), 8);
        assert!(plan.skipped.is_empty());
    }

    #[test]
    fn arrange_fixed_windows_keep_size_in_every_grid_including_xp_strips() {
        let screen = fixture_screen(-1200, -200, 1200, 700);
        let area = work_area(&screen);
        let mut windows: Vec<_> = (1..=6).map(|hwnd| win(hwnd, 0, screen.rect)).collect();
        windows[2].rect.right = 800;
        windows[2].rect.bottom = 1000;
        windows[4].rect = Rect {
            left: -500,
            top: 40,
            right: -400,
            bottom: 105,
        };
        for (template, cols, rows) in [
            (LayoutTemplate::Stack, 2, 3),
            (LayoutTemplate::Tile, 3, 2),
            (LayoutTemplate::TileHorizontal, 1, 6),
            (LayoutTemplate::TileVertical, 6, 1),
        ] {
            let plan = plan_arrangement(
                &windows,
                std::slice::from_ref(&screen),
                ArrangeMode::CurrentScreen,
                template,
                Some(1),
                &[],
                None,
                |hwnd| !matches!(hwnd, 3 | 5),
            )
            .unwrap();
            assert!(plan.skipped.is_empty());
            assert_eq!(plan.rects.len(), 6);
            let cell = (
                (area.width() / cols).max(160),
                (area.height() / rows).max(160),
            );
            for (index, rect) in plan.rects.iter().enumerate() {
                assert!(area.contains(rect.left, rect.top));
                let expected = match index {
                    2 => (2000, 1200),
                    4 => (100, 65),
                    _ => cell,
                };
                assert_eq!((rect.width(), rect.height()), expected);
            }
            let last = plan.rects[5];
            assert_eq!(last.left, area.left + (cols - 1) * (area.width() / cols));
            assert_eq!(last.top, area.top + (rows - 1) * (area.height() / rows));
            if template == LayoutTemplate::TileHorizontal {
                assert!(last.bottom > area.bottom);
            }
        }
    }

    #[test]
    fn arrangement_plan_needs_two_eligible_windows() {
        let screen = fixture_screen(0, 0, 1920, 1080);
        let mut windows = vec![win(
            1,
            0,
            Rect {
                left: 100,
                top: 100,
                right: 500,
                bottom: 400,
            },
        )];
        windows.push(win(
            2,
            0,
            Rect {
                left: 100,
                top: 100,
                right: 500,
                bottom: 400,
            },
        ));
        windows[1].state = WindowState::Minimized;
        assert_eq!(
            plan_arrangement(
                &windows,
                std::slice::from_ref(&screen),
                ArrangeMode::CurrentScreen,
                LayoutTemplate::Cascade,
                Some(1),
                &[],
                None,
                |_| true,
            ),
            Err(ArrangeError::TooFewWindows)
        );
    }
}
