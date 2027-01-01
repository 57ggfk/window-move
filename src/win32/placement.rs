use super::ffi::{raw_to_rect, GetWindowPlacement, NativePlacement, RawRect, SetWindowPlacement};
use super::{is_current, window_placement};
use crate::i18n::errors;
use crate::model::{Rect, Screen, ScreenTarget, WindowPlacement, WindowState, WindowTarget};
use std::io;
use std::mem;

const SW_SHOWNOACTIVATE: u32 = 4;
const SW_SHOWMINNOACTIVE: u32 = 7;
const SW_SHOWMAXIMIZED: u32 = 3;
const WPF_RESTORETOMAXIMIZED: u32 = 2;

#[derive(Clone, Copy, Debug)]
pub(crate) struct WindowPosition {
    pub(crate) target: WindowTarget,
    screen: ScreenTarget,
    placement: WindowPlacement,
    native: NativePlacement,
    pub(super) preserve_z_order: bool,
}

impl WindowPosition {
    pub(super) fn normal_rect(self) -> Rect {
        if self.placement.state == WindowState::Normal {
            self.placement.rect
        } else {
            raw_to_rect(self.native.normal_position)
        }
    }

    pub(super) fn restore_for_arrange(self, allow_topmost: bool) -> io::Result<WindowPlacement> {
        if self.placement.state == WindowState::Normal {
            return Ok(self.placement);
        }
        let mut native = self.native;
        native.flags &= !WPF_RESTORETOMAXIMIZED;
        native.show_cmd = SW_SHOWNOACTIVATE;
        self.apply_placement(&native)?;
        window_placement(self.target.hwnd)
            .filter(|now| {
                now.state == WindowState::Normal
                    && (allow_topmost || !now.topmost)
                    && is_current(self.target)
            })
            .ok_or_else(|| io::Error::other(errors::RESTORE_FAILED))
    }

    fn apply_placement(self, native: &NativePlacement) -> io::Result<()> {
        // Changing the show state can raise a window even with SW_SHOWNOACTIVATE.
        // Anchor each change to the current neighbor, including when undoing it.
        let above = self
            .preserve_z_order
            .then(|| super::windows::visible_predecessor(self.target.hwnd))
            .flatten();
        if unsafe { SetWindowPlacement(self.target.hwnd, native) } == 0 {
            return Err(io::Error::last_os_error());
        }
        if let Some(above) = above {
            if !is_current(self.target) || !is_current(above) {
                return Err(io::Error::other(errors::ARRANGE_CHANGED));
            }
            if super::windows::visible_predecessor(self.target.hwnd) != Some(above) {
                super::actions::return_below(self.target.hwnd, above.hwnd)?;
            }
        }
        Ok(())
    }

    pub(crate) fn placement(self) -> WindowPlacement {
        self.placement
    }

    pub(crate) fn screen(self) -> ScreenTarget {
        self.screen
    }

    pub(crate) fn changed(self, position: WindowPlacement) -> bool {
        self.placement.rect != position.rect
            || self.placement.monitor != position.monitor
            || self.placement.state != position.state
    }
}

pub(super) fn native_placement(hwnd: usize) -> io::Result<NativePlacement> {
    let mut native: NativePlacement = unsafe { mem::zeroed() };
    native.length = mem::size_of::<NativePlacement>() as u32;
    if unsafe { GetWindowPlacement(hwnd, &mut native) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(native)
}

pub(crate) fn capture_position(
    target: WindowTarget,
    screens: &[Screen],
) -> io::Result<WindowPosition> {
    if !is_current(target) {
        return Err(io::Error::other(errors::STALE));
    }
    let placement =
        window_placement(target.hwnd).ok_or_else(|| io::Error::other(errors::READ_POSITION))?;
    let screen = screens
        .iter()
        .find(|screen| screen.monitor == placement.monitor)
        .ok_or_else(|| io::Error::other(errors::SCREEN_LOST))?
        .target();
    let native = native_placement(target.hwnd)?;
    Ok(WindowPosition {
        target,
        screen,
        placement,
        native,
        preserve_z_order: false,
    })
}

pub(crate) fn restore_position(
    position: WindowPosition,
    screens: &[Screen],
) -> io::Result<WindowPlacement> {
    if position.screen.index_in(screens).is_none() {
        return Err(io::Error::other(errors::SCREEN_LOST));
    }
    if !is_current(position.target) {
        return Err(io::Error::other(errors::STALE));
    }
    let mut native = position.native;
    native.show_cmd = match position.placement.state {
        WindowState::Normal => SW_SHOWNOACTIVATE,
        WindowState::Minimized => SW_SHOWMINNOACTIVE,
        WindowState::Maximized => SW_SHOWMAXIMIZED,
    };
    position.apply_placement(&native)?;
    let current = capture_position(position.target, screens)?;
    if current.screen != position.screen
        || current.placement.state != position.placement.state
        || current.native.normal_position != position.native.normal_position
    {
        return Err(io::Error::other(errors::RESTORE_FAILED));
    }
    Ok(current.placement)
}

fn drop_rect(rect: Rect, screen: &Screen, point: Option<(i32, i32)>, workspace: bool) -> RawRect {
    let work = screen.work_rect.unwrap_or(screen.rect);
    let (w, h) = (rect.width(), rect.height());
    let (x, y) = point.unwrap_or((work.left + work.width() / 2, work.top + work.height() / 2));
    let mut left = (x - w / 2).clamp(work.left, (work.right - w).max(work.left));
    let mut top = (y - h / 2).clamp(work.top, (work.bottom - h).max(work.top));
    if workspace {
        left -= work.left - screen.rect.left;
        top -= work.top - screen.rect.top;
    }
    RawRect {
        left,
        top,
        right: left + w,
        bottom: top + h,
    }
}

/// Commit the drop through WINDOWPLACEMENT so crossing a monitor boundary
/// while the pointer is down never restores or activates the source.
pub(crate) fn move_minimized(
    before: WindowPosition,
    screens: &[Screen],
    destination: ScreenTarget,
    point: Option<(i32, i32)>,
) -> io::Result<WindowPlacement> {
    let index = destination
        .index_in(screens)
        .ok_or_else(|| io::Error::other("Display changed"))?;
    let rect = before.placement.rect;
    if before.placement.state != WindowState::Minimized
        || !rect.valid_restore_bounds()
        || before.screen.index_in(screens).is_none()
        || !is_current(before.target)
    {
        return Err(io::Error::other("Invalid restore position"));
    }
    let mut next = before;
    next.screen = destination;
    next.native.normal_position = drop_rect(
        rect,
        &screens[index],
        point,
        super::windows::uses_workspace(before.target.hwnd),
    );
    if point.is_some() {
        next.native.flags &= !WPF_RESTORETOMAXIMIZED;
        next.placement.state = WindowState::Normal;
    }
    restore_position(next, screens).or_else(|error| {
        if is_current(before.target)
            && window_placement(before.target.hwnd).is_some_and(|now| before.changed(now))
        {
            restore_position(before, &super::enumerate_screens()?)?;
        }
        Err(error)
    })
}

#[test]
fn minimized_drop_uses_target_workspace_and_clamps_to_taskbar() {
    let screen = Screen {
        monitor: 5,
        dpi: 144,
        primary: false,
        rect: Rect {
            left: -1600,
            top: -200,
            right: 0,
            bottom: 700,
        },
        work_rect: Some(Rect {
            left: -1540,
            top: -160,
            right: 0,
            bottom: 700,
        }),
    };
    let rect = Rect {
        right: 400,
        bottom: 240,
        ..Default::default()
    };
    let point = Some((-1590, -185));
    let regular = drop_rect(rect, &screen, point, true);
    assert_eq!((regular.left, regular.top), (-1600, -200));
    let tool = drop_rect(rect, &screen, point, false);
    assert_eq!((tool.left, tool.top), (-1540, -160));
    let centered = drop_rect(rect, &screen, None, true);
    assert_eq!((centered.left, centered.top), (-1030, 110));
}
