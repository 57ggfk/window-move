//! Pure layout-template geometry and deterministic window selection.
#![forbid(unsafe_code)]

use crate::model::{is_offscreen, Rect, Screen, WindowInfo, WindowState, WindowTarget};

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
    InvalidBounds,
    TooFewWindows,
}

/// Why one window is left out of a single-window template plan.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TemplateSkipReason {
    Minimized,
    /// Centering never restores a maximized window; the user restores it first.
    Maximized,
    InvalidBounds,
    ScreenTooSmall,
    ScreenChanged,
    Missing,
}

impl TemplateSkipReason {
    pub fn label_key(self) -> &'static str {
        match self {
            Self::Minimized => "template_skip_minimized",
            Self::Maximized => "template_skip_maximized",
            Self::InvalidBounds => "template_skip_invalid",
            Self::ScreenTooSmall => "template_skip_small",
            Self::ScreenChanged => "template_skip_screen",
            Self::Missing => "template_skip_missing",
        }
    }
}

/// What one single-window template does with a window in a given state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TemplateRoute {
    /// A normal window is placed immediately.
    Apply,
    /// A maximized window is only placed after an explicit confirmation.
    Preview,
    /// The window is left alone and the reason is shown.
    Skip(TemplateSkipReason),
}

/// Route one window by state. A minimized window is never touched, and
/// centering never restores a maximized window on its own.
pub fn single_template_route(state: WindowState, template: LayoutTemplate) -> TemplateRoute {
    if template.is_arrangement() {
        return TemplateRoute::Skip(TemplateSkipReason::Missing);
    }
    match state {
        WindowState::Normal => TemplateRoute::Apply,
        WindowState::Minimized => TemplateRoute::Skip(TemplateSkipReason::Minimized),
        WindowState::Maximized if template == LayoutTemplate::Center => {
            TemplateRoute::Skip(TemplateSkipReason::Maximized)
        }
        WindowState::Maximized => TemplateRoute::Preview,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TemplateSkipped {
    pub hwnd: usize,
    pub title: String,
    pub reason: TemplateSkipReason,
}

/// One window that a single-window template will place.
#[derive(Clone, Debug, PartialEq)]
pub struct TemplateItem {
    pub window: WindowInfo,
    pub screen: usize,
    pub rect: Rect,
    pub size: ArrangeSize,
    /// The window is maximized and will be restored before it is placed.
    pub restores_maximized: bool,
}

/// The per-window outcome of applying one single-window template.
#[derive(Clone, Debug, PartialEq)]
pub struct TemplatePlan {
    pub template: LayoutTemplate,
    pub items: Vec<TemplateItem>,
    pub skipped: Vec<TemplateSkipped>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArrangeMode {
    CurrentScreen,
    Selected,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ArrangeOptions {
    pub maximized: bool,
    pub minimized: bool,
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
    pub options: ArrangeOptions,
    pub sizes: Vec<ArrangeSize>,
    pub blocked: Option<ArrangeError>,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArrangeSize {
    pub normal: Rect,
    pub min: (i32, i32),
    pub max: (i32, i32),
    pub resizable: bool,
}

impl ArrangeSize {
    pub fn fixed(normal: Rect) -> Self {
        let size = (normal.width(), normal.height());
        Self {
            normal,
            min: size,
            max: size,
            resizable: false,
        }
    }

    pub fn flexible(normal: Rect) -> Self {
        Self {
            normal,
            min: (1, 1),
            max: (i32::MAX, i32::MAX),
            resizable: true,
        }
    }
}

fn arrangement_skip_reason(
    win: &WindowInfo,
    screens: &[Screen],
    screen: &Screen,
    require_on_target: bool,
    options: ArrangeOptions,
) -> Option<ArrangeSkipReason> {
    match win.state {
        WindowState::Minimized if !options.minimized => return Some(ArrangeSkipReason::Minimized),
        WindowState::Maximized if !options.maximized => return Some(ArrangeSkipReason::Maximized),
        _ => {}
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

/// Grids follow the selection. Cascades use the same identities as the layout view.
pub fn plan_arrangement(
    windows: &[WindowInfo],
    screens: &[Screen],
    mode: ArrangeMode,
    template: LayoutTemplate,
    target_hwnd: Option<usize>,
    selected_handles: &[usize],
    target_screen: Option<usize>,
    options: ArrangeOptions,
    z_order: &[WindowTarget],
    size_for: impl Fn(&WindowInfo, &Screen) -> Option<ArrangeSize>,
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
        match arrangement_skip_reason(win, screens, screen, require_on_target, options) {
            Some(reason) => skipped.push(ArrangeSkipped {
                hwnd: win.hwnd,
                title: win.title.clone(),
                reason,
            }),
            None => eligible.push(win.clone()),
        }
    }
    if template == LayoutTemplate::Cascade {
        eligible = crate::layout::layout_front_to_back(&eligible, z_order)
            .into_iter()
            .cloned()
            .collect();
    }
    let mut sizes = Vec::with_capacity(eligible.len());
    eligible.retain(|win| {
        if let Some(size) = size_for(win, screen) {
            sizes.push(size);
            true
        } else {
            skipped.push(ArrangeSkipped {
                hwnd: win.hwnd,
                title: win.title.clone(),
                reason: ArrangeSkipReason::InvalidBounds,
            });
            false
        }
    });
    let mut planned = arrange_rects(template, screen, &sizes);
    // Alternating large and tiny strips can leave no room for the small
    // windows. Group similar limits only when the usual order cannot fit.
    if matches!(planned, Err(TemplatesError::ScreenTooSmall))
        && matches!(
            template,
            LayoutTemplate::TileHorizontal | LayoutTemplate::TileVertical
        )
    {
        let mut pairs: Vec<_> = eligible.into_iter().zip(sizes).collect();
        pairs.sort_by_key(|(_, size)| {
            std::cmp::Reverse(if template == LayoutTemplate::TileHorizontal {
                size.min.1
            } else {
                size.min.0
            })
        });
        (eligible, sizes) = pairs.into_iter().unzip();
        planned = arrange_rects(template, screen, &sizes);
    }
    let (rects, blocked) = match planned {
        Ok(rects) => (rects, None),
        Err(TemplatesError::TooFewWindows) => {
            if skipped.is_empty() {
                return Err(ArrangeError::TooFewWindows);
            }
            (Vec::new(), Some(ArrangeError::TooFewWindows))
        }
        Err(_) => (Vec::new(), Some(ArrangeError::ScreenTooSmall)),
    };
    Ok(ArrangePlan {
        options,
        sizes,
        blocked,
        mode,
        template,
        screen: screen_index,
        destination: screen.clone(),
        participants: eligible,
        skipped,
        rects,
    })
}

/// A partition specifies its full extent. Limits can make the result
/// larger or smaller than the slot, so align it to the requested outer edges.
pub fn plan_single(
    template: LayoutTemplate,
    screen: &Screen,
    size: ArrangeSize,
) -> Result<Rect, TemplatesError> {
    use LayoutTemplate::*;
    if template.is_arrangement() {
        return Err(TemplatesError::TooFewWindows);
    }
    if !size.normal.valid_restore_bounds() {
        return Err(TemplatesError::InvalidBounds);
    }
    let area = work_area(screen);
    if !usable(area) {
        return Err(TemplatesError::ScreenTooSmall);
    }

    let center = template == Center;
    let right = matches!(template, RightHalf | QuadrantTopRight | QuadrantBottomRight);
    let bottom = matches!(template, QuadrantBottomLeft | QuadrantBottomRight);
    let half = matches!(template, LeftHalf | RightHalf);
    let split = |length: i32, second: bool| {
        if second {
            length - length / 2
        } else {
            length / 2
        }
    };
    let fit = |length: i32, requested: i32, normal: i32, min: i32, max: i32| {
        // Centering only moves the window: it keeps its size whenever the
        // work area can hold it, and shrinks it only when it cannot.
        if center && normal <= length {
            return Ok(normal);
        }
        // A partition asks for its full extent. Limits may make the result
        // smaller or larger, so the window keeps its size and crosses the
        // midline instead of leaving the work area.
        let upper = max.min(length);
        if min < 1 || min > upper {
            return Err(TemplatesError::ScreenTooSmall);
        }
        Ok(requested.clamp(min, upper))
    };
    let w = area.width();
    let h = area.height();
    let width = fit(
        w,
        if center { w } else { split(w, right) },
        size.normal.width(),
        size.min.0,
        size.max.0,
    )?;
    let height = fit(
        h,
        if center || half { h } else { split(h, bottom) },
        size.normal.height(),
        size.min.1,
        size.max.1,
    )?;
    let left = if center {
        area.left + (w - width) / 2
    } else if right {
        area.right - width
    } else {
        area.left
    };
    let top = if center || half {
        area.top + (h - height) / 2
    } else if bottom {
        area.bottom - height
    } else {
        area.top
    };
    Ok(Rect {
        left,
        top,
        right: left + width,
        bottom: top + height,
    })
}

/// Plan one single-window template for every handle, each on its own screen.
/// Minimized windows are always skipped. A maximized window is restored and
/// placed for a partition, and skipped for centering.
pub fn plan_templates(
    windows: &[WindowInfo],
    handles: &[usize],
    screens: &[Screen],
    template: LayoutTemplate,
    size_for: impl Fn(&WindowInfo, &Screen) -> Option<ArrangeSize>,
) -> Result<TemplatePlan, TemplatesError> {
    if template.is_arrangement() {
        return Err(TemplatesError::TooFewWindows);
    }
    let mut items = Vec::with_capacity(handles.len());
    let mut skipped = Vec::new();
    for &hwnd in handles {
        let Some(win) = windows.iter().find(|win| win.hwnd == hwnd) else {
            skipped.push(TemplateSkipped {
                hwnd,
                title: format!("#{hwnd}"),
                reason: TemplateSkipReason::Missing,
            });
            continue;
        };
        let skip = |reason| TemplateSkipped {
            hwnd,
            title: win.title.clone(),
            reason,
        };
        let Some(screen) = screens.get(win.screen) else {
            skipped.push(skip(TemplateSkipReason::ScreenChanged));
            continue;
        };
        match win.state {
            WindowState::Minimized => {
                skipped.push(skip(TemplateSkipReason::Minimized));
                continue;
            }
            WindowState::Maximized if template == LayoutTemplate::Center => {
                skipped.push(skip(TemplateSkipReason::Maximized));
                continue;
            }
            _ => {}
        }
        let Some(size) = size_for(win, screen) else {
            skipped.push(skip(TemplateSkipReason::InvalidBounds));
            continue;
        };
        match plan_single(template, screen, size) {
            Ok(rect) => items.push(TemplateItem {
                window: win.clone(),
                screen: win.screen,
                rect,
                size,
                restores_maximized: win.state == WindowState::Maximized,
            }),
            Err(TemplatesError::InvalidBounds) => {
                skipped.push(skip(TemplateSkipReason::InvalidBounds))
            }
            Err(_) => skipped.push(skip(TemplateSkipReason::ScreenTooSmall)),
        }
    }
    Ok(TemplatePlan {
        template,
        items,
        skipped,
    })
}

mod arrangement;
use arrangement::arrange_rects;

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
    use crate::model::WindowPlacement;

    fn plan_arrange(
        template: LayoutTemplate,
        screen: &Screen,
        originals: &[Rect],
    ) -> Result<Vec<Rect>, TemplatesError> {
        let sizes: Vec<_> = originals
            .iter()
            .copied()
            .map(ArrangeSize::flexible)
            .collect();
        arrange_rects(template, screen, &sizes)
    }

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
        let left = plan_single(
            LayoutTemplate::LeftHalf,
            &screen,
            ArrangeSize::flexible(current.rect),
        )
        .unwrap();
        let right = plan_single(
            LayoutTemplate::RightHalf,
            &screen,
            ArrangeSize::flexible(current.rect),
        )
        .unwrap();
        assert_eq!(left.width(), area.width() / 2);
        assert_eq!(left.height(), area.height());
        assert_eq!(right.width(), area.width() - area.width() / 2);
        assert_eq!(left.right, right.left);
        assert_eq!(right.height(), area.height());
        assert_eq!(left.left, area.left);
        assert_eq!(
            right.right,
            area.right - (area.width() - current.rect.width()) % 2
        );
        assert!(left.right <= area.left + area.width() / 2);
        assert!(right.left >= area.left + area.width() / 2);
        assert_eq!(left.top + left.height() / 2, area.top + area.height() / 2);
        assert_eq!(right.top + right.height() / 2, area.top + area.height() / 2);

        let q1 = plan_single(
            LayoutTemplate::QuadrantTopLeft,
            &screen,
            ArrangeSize::flexible(current.rect),
        )
        .unwrap();
        let q2 = plan_single(
            LayoutTemplate::QuadrantTopRight,
            &screen,
            ArrangeSize::flexible(current.rect),
        )
        .unwrap();
        let q3 = plan_single(
            LayoutTemplate::QuadrantBottomLeft,
            &screen,
            ArrangeSize::flexible(current.rect),
        )
        .unwrap();
        let q4 = plan_single(
            LayoutTemplate::QuadrantBottomRight,
            &screen,
            ArrangeSize::flexible(current.rect),
        )
        .unwrap();
        assert_eq!(q1.right, q2.left);
        assert_eq!(q1.bottom, q3.top);
        assert_eq!(q3.right, q4.left);
        assert_eq!(q2.bottom, q4.top);
        assert_eq!(q1.right, area.left + area.width() / 2);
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

        let center = plan_single(
            LayoutTemplate::Center,
            &screen,
            ArrangeSize::flexible(current.rect),
        )
        .unwrap();
        assert_eq!(center.width(), current.rect.width());
        assert_eq!(center.height(), current.rect.height());
        assert_eq!(center.left + center.right, area.left + area.right);
        assert_eq!(center.top + center.bottom, area.top + area.bottom);
    }

    #[test]
    fn template_fill_aligns_odd_slots_and_constrained_windows() {
        use LayoutTemplate::*;
        let screen = fixture_screen(-1201, -901, 1201, 901);
        let area = work_area(&screen);
        let normal = Rect {
            left: -500,
            top: -300,
            right: -200,
            bottom: -100,
        };
        let flexible = ArrangeSize::flexible(normal);
        let fixed = ArrangeSize::fixed(normal);
        let center_x = area.left + area.width() / 2;
        let center_y = area.top + area.height() / 2;
        for (template, right, bottom) in [
            (QuadrantTopLeft, false, false),
            (QuadrantTopRight, true, false),
            (QuadrantBottomLeft, false, true),
            (QuadrantBottomRight, true, true),
        ] {
            let partition = plan_single(template, &screen, flexible).unwrap();
            assert_eq!(
                partition,
                Rect {
                    left: if right { center_x } else { area.left },
                    top: if bottom { center_y } else { area.top },
                    right: if right { area.right } else { center_x },
                    bottom: if bottom { area.bottom } else { center_y },
                }
            );
            let placed = plan_single(template, &screen, fixed).unwrap();
            assert_eq!((placed.width(), placed.height()), (300, 200));
            assert_eq!(
                placed.left,
                if right { area.right - 300 } else { area.left }
            );
            assert_eq!(
                placed.top,
                if bottom { area.bottom - 200 } else { area.top }
            );
        }
        for template in [LeftHalf, RightHalf] {
            let placed = plan_single(template, &screen, fixed).unwrap();
            assert_eq!(placed.top, area.top + (area.height() - 200) / 2);
            assert_eq!(
                placed.left,
                if template == LeftHalf {
                    area.left
                } else {
                    area.right - 300
                }
            );
        }
        let limited = ArrangeSize {
            min: (800, 100),
            max: (1000, 310),
            ..flexible
        };
        let placed = plan_single(QuadrantBottomRight, &screen, limited).unwrap();
        assert_eq!(
            placed,
            Rect {
                left: area.right - 800,
                top: area.bottom - 310,
                ..area
            }
        );
        let centered = plan_single(Center, &screen, limited).unwrap();
        assert_eq!((centered.width(), centered.height()), (300, 200));
        for template in [Center, LeftHalf, QuadrantBottomRight] {
            assert_eq!(
                plan_single(template, &screen, ArrangeSize::fixed(screen.rect)),
                Err(TemplatesError::ScreenTooSmall)
            );
        }
    }

    #[test]
    fn template_plan_reports_every_skip_reason_and_restores_maximized() {
        use LayoutTemplate::*;
        let mut screens = [
            fixture_screen(0, 0, 1920, 1080),
            fixture_screen(-1600, 0, 1600, 900),
        ];
        screens[1].monitor = 2;
        screens[1].primary = false;
        screens[1].dpi = 144;
        let rect = Rect {
            left: 40,
            top: 40,
            right: 340,
            bottom: 240,
        };
        let mut windows = vec![
            win(1, 0, rect),
            win(2, 1, rect),
            win(3, 0, rect),
            win(4, 0, rect),
            win(5, 0, rect),
        ];
        windows[2].state = WindowState::Maximized;
        windows[3].state = WindowState::Minimized;
        windows[4].screen = 7;
        let flexible = |win: &WindowInfo, _: &Screen| Some(ArrangeSize::flexible(win.rect));

        let plan = plan_templates(&windows, &[1, 2, 3, 4, 5, 6], &screens, LeftHalf, flexible)
            .expect("plan");
        let reasons: Vec<(usize, TemplateSkipReason)> = plan
            .skipped
            .iter()
            .map(|item| (item.hwnd, item.reason))
            .collect();
        assert_eq!(
            reasons,
            [
                (4, TemplateSkipReason::Minimized),
                (5, TemplateSkipReason::ScreenChanged),
                (6, TemplateSkipReason::Missing),
            ]
        );
        let placed: Vec<(usize, usize, bool)> = plan
            .items
            .iter()
            .map(|item| (item.window.hwnd, item.screen, item.restores_maximized))
            .collect();
        assert_eq!(placed, [(1, 0, false), (2, 1, false), (3, 0, true)]);
        // Every window uses the work area of its own screen.
        for item in &plan.items {
            let area = work_area(&screens[item.screen]);
            assert_eq!(item.rect.width(), area.width() / 2);
            assert_eq!(item.rect.height(), area.height());
            assert_eq!(item.rect.left, area.left);
        }
        assert_eq!(plan.items[0].rect.left, 8);
        assert_eq!(plan.items[1].rect.left, -1592);

        // Centering keeps a maximized window out of the plan.
        let centered = plan_templates(&windows, &[1, 3], &screens, Center, flexible).expect("plan");
        assert_eq!(centered.items.len(), 1);
        assert_eq!(centered.skipped.len(), 1);
        assert_eq!(centered.skipped[0].reason, TemplateSkipReason::Maximized);
        assert!(!centered.items[0].restores_maximized);

        // Invalid restore bounds and a work area that cannot hold the window
        // are reported instead of silently moving it.
        let invalid = |_: &WindowInfo, _: &Screen| None;
        let plan = plan_templates(&windows, &[1], &screens, LeftHalf, invalid).expect("plan");
        assert_eq!(plan.items.len(), 0);
        assert_eq!(plan.skipped[0].reason, TemplateSkipReason::InvalidBounds);
        let tiny = [fixture_screen(0, 0, 100, 100)];
        let plan = plan_templates(&windows[..1], &[1], &tiny, LeftHalf, flexible).expect("plan");
        assert_eq!(plan.skipped[0].reason, TemplateSkipReason::ScreenTooSmall);
        assert_eq!(
            plan_templates(&windows, &[1], &screens, Cascade, flexible),
            Err(TemplatesError::TooFewWindows)
        );
    }

    #[test]
    fn template_fill_keeps_a_constrained_window_inside_the_work_area() {
        use LayoutTemplate::*;
        // A side taskbar leaves a narrow, negative-origin work area.
        let mut screen = fixture_screen(-1600, -200, 1600, 900);
        screen.work_rect = Some(Rect {
            left: -1540,
            top: -200,
            right: -60,
            bottom: 700,
        });
        screen.dpi = 144;
        let area = work_area(&screen);
        let normal = Rect {
            left: -1500,
            top: -100,
            right: -1100,
            bottom: 100,
        };
        for (template, right, bottom) in [
            (LeftHalf, false, false),
            (RightHalf, true, false),
            (QuadrantTopLeft, false, false),
            (QuadrantTopRight, true, false),
            (QuadrantBottomLeft, false, true),
            (QuadrantBottomRight, true, true),
        ] {
            // A minimum larger than the partition may cross the midline, but
            // the whole window stays inside the work area.
            let large = ArrangeSize {
                min: (area.width() - 40, 200),
                ..ArrangeSize::flexible(normal)
            };
            let placed = plan_single(template, &screen, large).unwrap();
            assert_eq!(placed.width(), area.width() - 40);
            let partition_height = if matches!(template, LeftHalf | RightHalf) {
                area.height()
            } else if bottom {
                area.height() - area.height() / 2
            } else {
                area.height() / 2
            };
            assert_eq!(placed.height(), partition_height.max(200));
            assert!(placed.left >= area.left && placed.right <= area.right);
            assert!(placed.top >= area.top && placed.bottom <= area.bottom);
            assert_eq!(
                placed.left,
                if right {
                    area.right - (area.width() - 40)
                } else {
                    area.left
                }
            );
            // A maximum smaller than the partition keeps the outer edge.
            let small = ArrangeSize {
                max: (300, 180),
                ..ArrangeSize::flexible(normal)
            };
            let placed = plan_single(template, &screen, small).unwrap();
            assert_eq!((placed.width(), placed.height()), (300, 180));
            assert_eq!(
                placed.left,
                if right { area.right - 300 } else { area.left }
            );
            let top = if matches!(template, LeftHalf | RightHalf) {
                area.top + (area.height() - 180) / 2
            } else if bottom {
                area.bottom - 180
            } else {
                area.top
            };
            assert_eq!(placed.top, top);
        }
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
        let center = plan_single(
            LayoutTemplate::Center,
            &screen,
            ArrangeSize::flexible(huge_placement.rect),
        )
        .unwrap();
        let area = work_area(&screen);
        assert_eq!(center.width(), area.width());
        assert_eq!(center.height(), area.height());
        assert_eq!(
            plan_single(
                LayoutTemplate::Cascade,
                &screen,
                ArrangeSize::flexible(huge_placement.rect)
            ),
            Err(TemplatesError::TooFewWindows)
        );
        assert_eq!(
            plan_single(
                LayoutTemplate::LeftHalf,
                &screen,
                ArrangeSize::flexible(Rect::default())
            ),
            Err(TemplatesError::InvalidBounds)
        );
        assert_eq!(
            plan_single(
                LayoutTemplate::LeftHalf,
                &small_screen,
                ArrangeSize::flexible(huge_placement.rect)
            ),
            Err(TemplatesError::ScreenTooSmall)
        );
    }

    #[test]
    fn arrange_cascade_preserves_large_windows_and_allows_overflow() {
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
        let area = work_area(&screen);
        assert_eq!(
            area,
            Rect {
                left: -1132,
                top: -12,
                right: -8,
                bottom: 732,
            }
        );
        assert_eq!((planned[0].width(), planned[0].height()), (120, 75));
        assert_eq!((planned[0].left, planned[0].top), (-1084, 36));
        assert_eq!((planned[1].width(), planned[1].height()), (1700, 940));
        assert_eq!((planned[1].left, planned[1].top), (area.left, area.top));
        assert!(planned[1].right > area.right && planned[1].bottom > area.bottom);
        for rect in &planned {
            assert!(area.contains(rect.left, rect.top), "{rect:?}");
        }
    }

    #[test]
    fn arrange_cascade_compresses_step_so_every_top_left_stays_in_work_area() {
        let screen = fixture_screen(0, 0, 400, 300);
        let area = work_area(&screen);
        let originals = [Rect {
            left: 0,
            top: 0,
            right: 500,
            bottom: 400,
        }; 12];
        let planned = plan_arrange(LayoutTemplate::Cascade, &screen, &originals).unwrap();
        assert_eq!((planned[11].left, planned[11].top), (area.left, area.top));
        let step = planned[0].left - planned[1].left;
        assert_eq!(step, 25);
        assert_eq!(
            (planned[0].left, planned[0].top),
            (area.left + 11 * step, area.top + 11 * step)
        );
        for (index, rect) in planned.iter().enumerate() {
            let depth = 11 - index as i32;
            assert_eq!(rect.left, area.left + depth * step);
            assert_eq!(rect.top, area.top + depth * step);
            assert!(area.contains(rect.left, rect.top), "{rect:?}");
            assert_eq!((rect.width(), rect.height()), (500, 400));
        }
        assert!(planned[0].right > area.right && planned[0].bottom > area.bottom);
    }

    #[test]
    fn arrange_cascade_clamps_extreme_counts_to_the_inner_corner() {
        let screen = fixture_screen(0, 0, 100, 100);
        let area = work_area(&screen);
        let originals = [Rect {
            left: 0,
            top: 0,
            right: 200,
            bottom: 120,
        }; 100];
        let planned = plan_arrange(LayoutTemplate::Cascade, &screen, &originals).unwrap();
        assert_eq!(planned.len(), 100);
        assert_eq!((planned[99].left, planned[99].top), (area.left, area.top));
        let corner = (area.right - 1, area.bottom - 1);
        assert_eq!((planned[0].left, planned[0].top), corner);
        assert_eq!((planned[16].left, planned[16].top), corner);
        assert_eq!(
            (planned[17].left, planned[17].top),
            (corner.0 - 1, corner.1 - 1)
        );
        assert!(planned[..17]
            .iter()
            .all(|rect| (rect.left, rect.top) == corner));
        for rect in &planned {
            assert!(area.contains(rect.left, rect.top), "{rect:?}");
            assert_eq!((rect.width(), rect.height()), (200, 120));
        }
    }

    #[test]
    fn arrange_cascade_only_rejects_an_invalid_work_area() {
        let screen = fixture_screen(0, 0, 0, 100);
        assert_eq!(
            plan_arrange(
                LayoutTemplate::Cascade,
                &screen,
                &[Rect::default(), Rect::default()]
            ),
            Err(TemplatesError::ScreenTooSmall)
        );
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
        assert!(cascade[0].left > cascade[1].left && cascade[1].left > cascade[2].left);
        assert!(cascade[0].top > cascade[1].top && cascade[1].top > cascade[2].top);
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
                vec![plan_single(template, screen, ArrangeSize::flexible(current.rect)).unwrap()]
            };
            for rect in rects {
                if template == LayoutTemplate::Cascade {
                    assert!(area.contains(rect.left, rect.top), "{template:?} {rect:?}");
                } else {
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
    }

    #[test]
    fn half_and_corner_templates_bound_large_windows_and_center_preserves_size() {
        let screen = fixture_screen(-1440, -100, 1440, 900);
        let area = work_area(&screen);
        let mut window = WindowPlacement {
            rect: screen.rect,
            monitor: screen.monitor,
            state: WindowState::Normal,
            topmost: false,
        };
        for template in LayoutTemplate::ALL
            .into_iter()
            .filter(|t| !t.is_arrangement())
        {
            let planned =
                plan_single(template, &screen, ArrangeSize::flexible(window.rect)).unwrap();
            if template == LayoutTemplate::Center {
                assert_eq!(planned, area);
            } else {
                let half = matches!(
                    template,
                    LayoutTemplate::LeftHalf | LayoutTemplate::RightHalf
                );
                assert_eq!(planned.width(), area.width() / 2);
                assert_eq!(
                    planned.height(),
                    if half {
                        area.height()
                    } else {
                        area.height() / 2
                    }
                );
            }
        }
        window.rect = Rect {
            left: 0,
            top: 0,
            right: 100,
            bottom: 60,
        };
        let center = plan_single(
            LayoutTemplate::Center,
            &screen,
            ArrangeSize::flexible(window.rect),
        )
        .unwrap();
        assert_eq!((center.width(), center.height()), (100, 60));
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
            ArrangeOptions::default(),
            &[],
            |win, _| Some(ArrangeSize::flexible(win.rect)),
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
            ArrangeOptions::default(),
            &[],
            |win, _| Some(ArrangeSize::flexible(win.rect)),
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
            ArrangeOptions::default(),
            &[],
            |win, _| Some(ArrangeSize::flexible(win.rect)),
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
            ArrangeOptions::default(),
            &[],
            |win, _| Some(ArrangeSize::flexible(win.rect)),
        )
        .unwrap();
        assert_eq!(plan.participants.len(), 8);
        assert!(plan.skipped.is_empty());
    }

    #[test]
    fn arrange_strips_regroup_tall_windows_only_when_selection_order_cannot_fit() {
        let screen = fixture_screen(0, 0, 1643, 765);
        let windows: Vec<_> = (1..=6).map(|hwnd| win(hwnd, 0, screen.rect)).collect();
        let heights = [303, 39, 39, 175, 365, 39];
        let plan = plan_arrangement(
            &windows,
            &[screen],
            ArrangeMode::Selected,
            LayoutTemplate::TileHorizontal,
            Some(1),
            &[1, 2, 3, 4, 5, 6],
            None,
            ArrangeOptions::default(),
            &[],
            |win, _| {
                Some(ArrangeSize {
                    min: (136, heights[win.hwnd - 1]),
                    ..ArrangeSize::flexible(win.rect)
                })
            },
        )
        .unwrap();
        assert_eq!(plan.blocked, None);
        assert_eq!(plan.participants.len(), 6);
        for (win, rect) in plan.participants.iter().zip(&plan.rects) {
            assert_eq!(rect.height(), heights[win.hwnd - 1]);
        }
    }

    #[test]
    fn arrange_crowded_strips_leave_every_center_exposed_or_block() {
        let screen = fixture_screen(0, 0, 1643, 765);
        let area = work_area(&screen);
        let sizes = [365, 303, 175, 39, 39, 39].map(|height| ArrangeSize {
            min: (136, height),
            ..ArrangeSize::flexible(screen.rect)
        });
        let rows = arrange_rects(LayoutTemplate::TileHorizontal, &screen, &sizes).unwrap();
        for (i, row) in rows.iter().enumerate() {
            assert_eq!(row.height(), sizes[i].min.1);
            assert!(row.top >= area.top && row.bottom <= area.bottom);
            let center = row.top + row.height() / 2;
            assert!(rows
                .iter()
                .enumerate()
                .all(|(j, other)| j == i || !other.contains(row.left, center)));
        }
        let impossible = [ArrangeSize::fixed(area); 2];
        assert_eq!(
            arrange_rects(LayoutTemplate::TileHorizontal, &screen, &impossible),
            Err(TemplatesError::ScreenTooSmall)
        );
    }

    #[test]
    fn arrange_fixed_windows_and_tracking_limits_fit_every_grid() {
        let screen = fixture_screen(-1200, -200, 1200, 700);
        let area = work_area(&screen);
        let fixed = Rect {
            left: 0,
            top: 0,
            right: 310,
            bottom: 190,
        };
        let mut sizes = [ArrangeSize::flexible(screen.rect); 6];
        sizes[1].min = (280, 243);
        sizes[2] = ArrangeSize::fixed(fixed);
        sizes[4].max = (195, 100);
        for template in [
            LayoutTemplate::Stack,
            LayoutTemplate::Tile,
            LayoutTemplate::TileHorizontal,
            LayoutTemplate::TileVertical,
        ] {
            let rects = arrange_rects(template, &screen, &sizes).unwrap();
            assert_eq!((rects[2].width(), rects[2].height()), (310, 190));
            for (i, (rect, size)) in rects.iter().zip(sizes).enumerate() {
                assert!(rect.left >= area.left && rect.right <= area.right);
                assert!(rect.top >= area.top && rect.bottom <= area.bottom);
                assert!((size.min.0..=size.max.0).contains(&rect.width()));
                assert!((size.min.1..=size.max.1).contains(&rect.height()));
                assert!(!rects[..i].iter().any(|other| rect.intersects(other)));
            }
        }
        sizes[0] = ArrangeSize::fixed(screen.rect);
        assert_eq!(
            arrange_rects(LayoutTemplate::Tile, &screen, &sizes),
            Err(TemplatesError::ScreenTooSmall)
        );
        let cascade = arrange_rects(LayoutTemplate::Cascade, &screen, &sizes).unwrap();
        assert_eq!(
            (cascade[0].width(), cascade[0].height()),
            (screen.rect.width(), screen.rect.height())
        );
        assert_eq!((cascade[2].width(), cascade[2].height()), (310, 190));
        for rect in &cascade {
            assert!(area.contains(rect.left, rect.top), "{rect:?}");
        }
    }

    #[test]
    fn arrange_keeps_preview_when_including_minimized_could_enable_confirm() {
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
        for minimized in [false, true] {
            let preview = plan_arrangement(
                &windows,
                std::slice::from_ref(&screen),
                ArrangeMode::CurrentScreen,
                LayoutTemplate::Cascade,
                Some(1),
                &[],
                None,
                ArrangeOptions {
                    minimized,
                    maximized: false,
                },
                &[],
                |win, _| Some(ArrangeSize::flexible(win.rect)),
            )
            .unwrap();
            assert_eq!(
                preview.blocked,
                (!minimized).then_some(ArrangeError::TooFewWindows)
            );
            assert_eq!(preview.rects.len(), if minimized { 2 } else { 0 });
        }
    }
}
