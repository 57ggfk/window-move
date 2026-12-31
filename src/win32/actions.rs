use super::ffi::{
    raw_to_rect, GetActiveWindow, GetFocus, GetForegroundWindow, GetWindowLongPtrW, GetWindowRect,
    IsIconic, IsWindow, IsZoomed, PostMessageW, RawRect, SetForegroundWindow, SetWindowPos,
    ShowWindow, GWL_EXSTYLE, WS_EX_TOPMOST,
};
use super::windows::{window_placement, window_title};
use crate::i18n::errors;
use crate::model::{Rect, Screen, WindowAction, WindowPlacement, HWND};
use std::mem;

const SWP_NOSIZE: u32 = 0x0001;
const SWP_NOZORDER: u32 = 0x0004;
const SWP_NOACTIVATE: u32 = 0x0010;
const SW_RESTORE: i32 = 9;
const SW_MINIMIZE: i32 = 6;
const SW_MAXIMIZE: i32 = 3;
const WM_CLOSE: u32 = 0x0010;
const HWND_TOPMOST: HWND = -1isize as HWND;
const HWND_NOTOPMOST: HWND = -2isize as HWND;

fn restore_and_get_rect(hwnd: HWND) -> std::io::Result<Rect> {
    unsafe {
        if IsWindow(hwnd) == 0 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                errors::STALE_HANDLE,
            ));
        }
        if IsIconic(hwnd) != 0 {
            ShowWindow(hwnd, SW_RESTORE);
        }
        if IsZoomed(hwnd) != 0 {
            ShowWindow(hwnd, SW_RESTORE);
        }
        if IsIconic(hwnd) != 0 || IsZoomed(hwnd) != 0 {
            return Err(std::io::Error::other(errors::RESTORE_MOVE));
        }
        let mut rect: RawRect = mem::zeroed();
        if GetWindowRect(hwnd, &mut rect) == 0 {
            return Err(std::io::Error::last_os_error());
        }
        Ok(raw_to_rect(rect))
    }
}

/// Move a window to an absolute virtual-screen position, preserving size.
pub fn move_window(hwnd: HWND, x: i32, y: i32) -> std::io::Result<WindowPlacement> {
    move_window_with(hwnd, &|_| (x, y))
}

/// Move and resize a window to an exact virtual-screen rectangle.
pub(crate) fn move_window_rect(hwnd: HWND, rect: Rect) -> std::io::Result<WindowPlacement> {
    if unsafe { IsWindow(hwnd) } == 0 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            errors::STALE_HANDLE,
        ));
    }
    let _ = restore_and_get_rect(hwnd)?;
    set_window_rect(hwnd, rect, true)
}

fn position_flags(resize: bool) -> u32 {
    let flags = SWP_NOZORDER | SWP_NOACTIVATE;
    if resize {
        flags
    } else {
        flags | SWP_NOSIZE
    }
}

pub(super) fn return_below(hwnd: HWND, above: HWND) -> std::io::Result<()> {
    const SWP_NOMOVE: u32 = 0x0002;
    const SWP_NOOWNERZORDER: u32 = 0x0200;
    let flags = SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOMOVE | SWP_NOOWNERZORDER;
    unsafe {
        // A topmost insert-after handle could promote the restored window.
        if GetWindowLongPtrW(above, GWL_EXSTYLE) & WS_EX_TOPMOST == 0
            && SetWindowPos(hwnd, above, 0, 0, 0, 0, flags) == 0
        {
            return Err(std::io::Error::last_os_error());
        }
    }
    Ok(())
}

/// The caller has verified the normal state, including any confirmed restore.
pub(super) fn set_window_rect(
    hwnd: HWND,
    rect: Rect,
    resize: bool,
) -> std::io::Result<WindowPlacement> {
    unsafe {
        if SetWindowPos(
            hwnd,
            0,
            rect.left,
            rect.top,
            rect.width(),
            rect.height(),
            position_flags(resize),
        ) == 0
        {
            return Err(std::io::Error::last_os_error());
        }
    }
    window_placement(hwnd).ok_or_else(|| std::io::Error::other(errors::READ_MOVED))
}

#[test]
fn arrange_position_flags_preserve_z_order_focus_and_move_only_sizes() {
    assert_eq!(
        position_flags(false),
        SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE
    );
    assert_eq!(position_flags(true), SWP_NOZORDER | SWP_NOACTIVATE);
}

/// Resolve the target against the actual restored size before positioning the window.
pub fn move_window_with(
    hwnd: HWND,
    position: &dyn Fn(Rect) -> (i32, i32),
) -> std::io::Result<WindowPlacement> {
    move_window_traced(hwnd, &|rect| Ok(position(rect)), &Default::default())
}

pub(crate) fn move_window_traced(
    hwnd: HWND,
    position: &dyn Fn(Rect) -> std::io::Result<(i32, i32)>,
    trace: &crate::drag_trace::Trace,
) -> std::io::Result<WindowPlacement> {
    let rect = restore_and_get_rect(hwnd)?;
    let (x, y) = position(rect)?;
    let (width, height) = (rect.width(), rect.height());
    trace.measure("SetWindowPos", || unsafe {
        if SetWindowPos(hwnd, 0, x, y, width, height, SWP_NOZORDER | SWP_NOACTIVATE) == 0 {
            return Err(std::io::Error::last_os_error());
        }
        Ok(())
    })?;
    trace
        .measure("readback", || window_placement(hwnd))
        .ok_or_else(|| std::io::Error::other(errors::READ_MOVED))
}

/// Move a window to the center of a physical screen.
pub fn move_window_to_screen(
    hwnd: HWND,
    screen_index: usize,
    screens: &[Screen],
) -> std::io::Result<Rect> {
    let screen = screens.get(screen_index).ok_or_else(|| {
        std::io::Error::new(std::io::ErrorKind::InvalidInput, errors::SCREEN_RANGE)
    })?;
    if unsafe { IsWindow(hwnd) } == 0 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            errors::STALE_HANDLE,
        ));
    }
    let rect = restore_and_get_rect(hwnd)?;
    let (width, height) = (rect.width(), rect.height());
    let target_x = screen.rect.left + (screen.rect.width() - width) / 2;
    let target_y = screen.rect.top + (screen.rect.height() - height) / 2;
    unsafe {
        if SetWindowPos(
            hwnd,
            0,
            target_x,
            target_y,
            width,
            height,
            SWP_NOZORDER | SWP_NOACTIVATE,
        ) == 0
        {
            return Err(std::io::Error::last_os_error());
        }
    }
    Ok(Rect {
        left: target_x,
        top: target_y,
        right: target_x + width,
        bottom: target_y + height,
    })
}

// Called on the single manager UI thread. Recheck when processing queued input.
pub fn manager_focused() -> bool {
    unsafe { GetFocus() != 0 && GetActiveWindow() == GetForegroundWindow() }
}

/// Apply a window action. Manager self-actions are rejected.
pub fn apply_window_action(hwnd: HWND, action: WindowAction) -> std::io::Result<()> {
    const SWP_NOMOVE: u32 = 0x0002;
    unsafe {
        if IsWindow(hwnd) == 0 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                errors::STALE_HANDLE,
            ));
        }
        let lower_title = window_title(hwnd).to_lowercase();
        if lower_title.starts_with("window move")
            || lower_title.starts_with("window-move")
            || lower_title.starts_with("window_move")
        {
            return Err(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                errors::MANAGER_DISABLED,
            ));
        }
        match action {
            WindowAction::Minimize => {
                ShowWindow(hwnd, SW_MINIMIZE);
            }
            WindowAction::Restore => {
                ShowWindow(hwnd, SW_RESTORE);
            }
            WindowAction::Maximize => {
                ShowWindow(hwnd, SW_MAXIMIZE);
            }
            WindowAction::ToggleTopmost => {
                let topmost = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) & WS_EX_TOPMOST != 0;
                let after = if topmost {
                    HWND_NOTOPMOST
                } else {
                    HWND_TOPMOST
                };
                if SetWindowPos(
                    hwnd,
                    after,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                ) == 0
                {
                    return Err(std::io::Error::last_os_error());
                }
                let current = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) & WS_EX_TOPMOST != 0;
                if current == topmost || IsWindow(hwnd) == 0 {
                    return Err(std::io::Error::other(errors::VERIFY_TOPMOST));
                }
            }
            WindowAction::Close => {
                if PostMessageW(hwnd, WM_CLOSE, 0, 0) == 0 {
                    return Err(std::io::Error::last_os_error());
                }
            }
            WindowAction::Activate => {
                if IsIconic(hwnd) != 0 {
                    ShowWindow(hwnd, SW_RESTORE);
                }
                if SetForegroundWindow(hwnd) == 0 && GetForegroundWindow() != hwnd {
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::PermissionDenied,
                        errors::ACTIVATE_DENIED,
                    ));
                }
            }
        }
    }
    Ok(())
}
