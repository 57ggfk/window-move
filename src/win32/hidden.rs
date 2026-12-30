//! Win32 primitives for hiding and safely restoring user windows.

use super::ffi::{
    raw_to_rect, GetWindowLongPtrW, GetWindowPlacement, GetWindowRect, IsIconic, IsWindow,
    IsWindowVisible, IsZoomed, NativePlacement, RawPoint, RawRect, SetForegroundWindow,
    SetWindowPlacement, SetWindowPos, ShowWindow, GWL_EXSTYLE, WS_EX_TOPMOST,
};
use super::windows::{process_path, window_pid, window_placement, window_title};
use crate::hidden::{
    HiddenPlacement, HiddenStore, HiddenWindow, IdentityError, RestoreFailure, RestoreReport,
    Visibility,
};
use crate::i18n::errors;
use crate::model::{Screen, WindowInfo, WindowState, WindowTarget};
use std::ffi::OsString;
use std::io;
use std::mem;
use std::os::windows::ffi::OsStringExt;

const SW_HIDE: i32 = 0;
const SW_SHOWNOACTIVATE: u32 = 4;
const SW_SHOWMINNOACTIVE: u32 = 7;
const SW_SHOWMAXIMIZED: u32 = 3;
const SW_SHOW: i32 = 5;
const SW_RESTORE: i32 = 9;
const SWP_NOSIZE: u32 = 0x0001;
const SWP_NOMOVE: u32 = 0x0002;
const SWP_NOACTIVATE: u32 = 0x0010;
const HWND_TOPMOST: usize = -1isize as usize;
const HWND_NOTOPMOST: usize = -2isize as usize;

pub(crate) fn wait_for_restored_frame() {
    #[link(name = "dwmapi")]
    extern "system" {
        fn DwmFlush() -> i32;
    }
    unsafe { DwmFlush() };
}

fn manager_window(title: &str) -> bool {
    let title = title.to_lowercase();
    title.starts_with("window move")
        || title.starts_with("window-move")
        || title.starts_with("window_move")
}

fn capture_native(hwnd: usize) -> io::Result<NativePlacement> {
    let mut native: NativePlacement = unsafe { mem::zeroed() };
    native.length = mem::size_of::<NativePlacement>() as u32;
    if unsafe { GetWindowPlacement(hwnd, &mut native) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(native)
}

fn native_placement(native: NativePlacement, fallback: crate::model::Rect) -> HiddenPlacement {
    let normal = raw_to_rect(native.normal_position);
    HiddenPlacement {
        flags: native.flags,
        min_position: (native.min_position.x, native.min_position.y),
        max_position: (native.max_position.x, native.max_position.y),
        normal: normal
            .valid_restore_bounds()
            .then_some(normal)
            .unwrap_or(fallback),
    }
}

/// Read identity and geometry without requiring the window to be visible.
/// Hidden windows still answer GetWindowPlacement, title, PID and process
/// queries; only enumeration and `window_placement` require WS_VISIBLE.
pub fn read_identity(hwnd: usize) -> Option<WindowInfo> {
    if unsafe { IsWindow(hwnd) } == 0 {
        return None;
    }
    let pid = window_pid(hwnd)?;
    let title = unsafe { window_title(hwnd) };
    if title.is_empty() {
        return None;
    }
    let program = unsafe { process_path(pid) }.and_then(|path| {
        OsString::from_wide(&path)
            .to_string_lossy()
            .rsplit(['\\', '/'])
            .next()
            .map(str::to_string)
    })?;
    let native = capture_native(hwnd).ok()?;
    let state = if unsafe { IsIconic(hwnd) } != 0 {
        WindowState::Minimized
    } else if unsafe { IsZoomed(hwnd) } != 0 {
        WindowState::Maximized
    } else {
        WindowState::Normal
    };
    let mut raw: RawRect = unsafe { mem::zeroed() };
    let normal = raw_to_rect(native.normal_position);
    let rect = if state == WindowState::Minimized && normal.valid_restore_bounds() {
        normal
    } else if unsafe { GetWindowRect(hwnd, &mut raw) } != 0 {
        raw_to_rect(raw)
    } else {
        return None;
    };
    Some(WindowInfo {
        hwnd,
        pid,
        title,
        program,
        screen: 0,
        rect,
        state,
        topmost: unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) & WS_EX_TOPMOST != 0 },
    })
}

fn read_failure(hwnd: usize) -> RestoreFailure {
    if unsafe { IsWindow(hwnd) } == 0 {
        RestoreFailure::Gone
    } else {
        RestoreFailure::Unreadable
    }
}

/// Probe ledger handles directly, including ignored, cloaked and hidden windows.
pub fn probe_hidden(entry: &HiddenWindow) -> Result<Visibility, RestoreFailure> {
    let hwnd = entry.hwnd;
    if unsafe { IsWindow(hwnd) } == 0 {
        return Err(RestoreFailure::Gone);
    }
    if window_pid(hwnd).is_some_and(|pid| pid != entry.pid) {
        return Err(RestoreFailure::Identity(IdentityError::ReusedHandle));
    }
    let live = read_identity(hwnd).ok_or_else(|| read_failure(hwnd))?;
    entry
        .verify_identity(&live)
        .map_err(RestoreFailure::Identity)?;
    if manager_window(&live.title) {
        return Err(RestoreFailure::Identity(IdentityError::Changed));
    }
    let visible = unsafe { IsWindowVisible(hwnd) } != 0;
    match window_pid(hwnd) {
        None => Err(read_failure(hwnd)),
        Some(pid) if pid != entry.pid => Err(RestoreFailure::Identity(IdentityError::ReusedHandle)),
        Some(_) if visible => Ok(Visibility::Visible),
        Some(_) => Ok(Visibility::Hidden),
    }
}

pub fn hide_window(
    hwnd: usize,
    screens: &[Screen],
    expected: Option<WindowTarget>,
) -> io::Result<HiddenWindow> {
    if unsafe { IsWindow(hwnd) } == 0 || unsafe { IsWindowVisible(hwnd) } == 0 {
        return Err(io::Error::other(errors::STALE));
    }
    let live = read_identity(hwnd).ok_or_else(|| io::Error::other(errors::STALE))?;
    if manager_window(&live.title) || expected.is_some_and(|target| live.target() != target) {
        return Err(io::Error::other(errors::STALE));
    }
    let placement =
        window_placement(hwnd).ok_or_else(|| io::Error::other(errors::READ_POSITION))?;
    let native = capture_native(hwnd).map_err(|_| io::Error::other(errors::READ_POSITION))?;
    let screen_index = placement.screen_index(screens);
    let monitor = screens
        .get(screen_index)
        .map(|screen| screen.monitor)
        .ok_or_else(|| io::Error::other(errors::NO_DISPLAY))?;
    let entry = HiddenWindow::from_capture(
        live.hwnd,
        live.pid,
        live.title,
        live.program,
        screen_index,
        monitor,
        placement.rect,
        native_placement(native, placement.rect),
        placement.state,
        placement.topmost,
    );
    if probe_hidden(&entry) != Ok(Visibility::Visible) {
        return Err(io::Error::other(errors::STALE));
    }
    unsafe { ShowWindow(hwnd, SW_HIDE) };
    if unsafe { IsWindow(hwnd) } == 0 {
        return Err(io::Error::other(errors::STALE));
    }
    if unsafe { IsWindowVisible(hwnd) } != 0 {
        return Err(io::Error::other(errors::HIDE_DENIED));
    }
    Ok(entry)
}

fn expected_state(entry: &HiddenWindow, activate: bool) -> Option<WindowState> {
    if activate && entry.state == WindowState::Minimized {
        None
    } else {
        Some(entry.state)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum RestoreOutcome {
    Restored,
    AlreadyVisible,
}

pub fn restore_hidden(
    entry: &HiddenWindow,
    screens: &[Screen],
    target_screen: Option<usize>,
    activate: bool,
) -> Result<RestoreOutcome, RestoreFailure> {
    if let Some(reason) = &entry.failure {
        return Err(reason.clone());
    }
    let (resolved, screen_index, fallback) =
        HiddenStore::restore_rect(entry, screens, target_screen)
            .ok_or_else(|| RestoreFailure::Denied("display unavailable".into()))?;
    let monitor = screens[screen_index].monitor;
    let normal_rect = if target_screen.is_some() || fallback {
        resolved
    } else if entry.placement.normal.valid_restore_bounds() {
        entry.placement.normal
    } else {
        resolved
    };
    let show_cmd = match entry.state {
        WindowState::Normal => SW_SHOWNOACTIVATE,
        WindowState::Minimized => SW_SHOWMINNOACTIVE,
        WindowState::Maximized => SW_SHOWMAXIMIZED,
    };
    let native = NativePlacement {
        length: mem::size_of::<NativePlacement>() as u32,
        flags: entry.placement.flags,
        show_cmd,
        min_position: RawPoint {
            x: entry.placement.min_position.0,
            y: entry.placement.min_position.1,
        },
        max_position: RawPoint {
            x: entry.placement.max_position.0,
            y: entry.placement.max_position.1,
        },
        normal_position: RawRect {
            left: normal_rect.left,
            top: normal_rect.top,
            right: normal_rect.right,
            bottom: normal_rect.bottom,
        },
    };
    // The application may have shown the window since the batch was assembled.
    if probe_hidden(entry)? == Visibility::Visible {
        return Ok(RestoreOutcome::AlreadyVisible);
    }
    if unsafe { SetWindowPlacement(entry.hwnd, &native) } == 0 {
        return Err(RestoreFailure::Denied(
            io::Error::last_os_error().to_string(),
        ));
    }
    let after_zorder = if entry.topmost {
        HWND_TOPMOST
    } else {
        HWND_NOTOPMOST
    };
    if unsafe {
        SetWindowPos(
            entry.hwnd,
            after_zorder,
            0,
            0,
            0,
            0,
            SWP_NOSIZE | SWP_NOMOVE | SWP_NOACTIVATE,
        )
    } == 0
    {
        return Err(RestoreFailure::Denied(
            io::Error::last_os_error().to_string(),
        ));
    }
    if activate {
        if entry.state == WindowState::Minimized {
            unsafe { ShowWindow(entry.hwnd, SW_RESTORE) };
        } else if entry.state == WindowState::Maximized {
            unsafe { ShowWindow(entry.hwnd, SW_SHOW) };
        }
        unsafe { SetForegroundWindow(entry.hwnd) };
    }
    let after = window_placement(entry.hwnd).ok_or_else(|| read_failure(entry.hwnd))?;
    let current = read_identity(entry.hwnd).ok_or_else(|| read_failure(entry.hwnd))?;
    entry
        .verify_identity(&current)
        .map_err(RestoreFailure::Identity)?;
    if after.monitor != monitor {
        return Err(RestoreFailure::Denied("monitor verification failed".into()));
    }
    if let Some(state) = expected_state(entry, activate) {
        if after.state != state {
            return Err(RestoreFailure::Denied("state verification failed".into()));
        }
    } else if after.state == WindowState::Minimized {
        return Err(RestoreFailure::Denied(
            "activation did not restore minimized state".into(),
        ));
    }
    if after.topmost != entry.topmost {
        return Err(RestoreFailure::Denied("topmost verification failed".into()));
    }
    let native_after =
        capture_native(entry.hwnd).map_err(|error| RestoreFailure::Denied(error.to_string()))?;
    if raw_to_rect(native_after.normal_position) != normal_rect {
        return Err(RestoreFailure::Denied(
            "position verification failed".into(),
        ));
    }
    Ok(RestoreOutcome::Restored)
}

pub fn restore_batch(
    entries: &[HiddenWindow],
    screens: &[Screen],
    target_screen: Option<usize>,
    activate_first: bool,
) -> RestoreReport {
    let mut report = RestoreReport::default();
    for entry in entries {
        let activate = activate_first && report.restored.is_empty();
        match restore_hidden(entry, screens, target_screen, activate) {
            Ok(RestoreOutcome::Restored) => report.restored.push(entry.clone()),
            Ok(RestoreOutcome::AlreadyVisible) => report.already_visible.push(entry.id()),
            Err(failure) => report.failed.push((entry.clone(), failure)),
        }
    }
    report
}
