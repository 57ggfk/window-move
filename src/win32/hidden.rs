//! Win32 primitives for hiding and safely restoring user windows.

use super::ffi::{
    raw_to_rect, GetWindowPlacement, IsIconic, IsWindow, IsWindowVisible, NativePlacement,
    SetForegroundWindow, SetWindowPos, ShowWindow,
};
use super::windows::{process_path, window_pid, window_placement, window_title};
use crate::hidden::{
    HiddenPlacement, HiddenWindow, IdentityError, RestoreFailure, RestoreReport, Visibility,
    WindowIdentity,
};
use crate::i18n::errors;
use crate::model::{Screen, WindowTarget};
use std::ffi::OsString;
use std::io;
use std::mem;
use std::os::windows::ffi::OsStringExt;

const SW_HIDE: i32 = 0;
const SW_RESTORE: i32 = 9;
const SWP_NOSIZE: u32 = 0x0001;
const SWP_NOMOVE: u32 = 0x0002;
const SWP_NOZORDER: u32 = 0x0004;
const SWP_NOACTIVATE: u32 = 0x0010;
const SWP_SHOWWINDOW: u32 = 0x0040;
const SWP_NOOWNERZORDER: u32 = 0x0200;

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

/// Geometry is irrelevant to identity, including after a monitor change.
pub fn read_identity(hwnd: usize) -> Option<WindowIdentity> {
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
    Some(WindowIdentity {
        target: WindowTarget { hwnd, pid },
        title,
        program,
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
    if manager_window(&live.title) || expected.is_some_and(|target| live.target != target) {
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
        live.target.hwnd,
        live.target.pid,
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

#[derive(Debug, PartialEq, Eq)]
pub enum RestoreOutcome {
    Restored,
    AlreadyVisible,
}

pub fn restore_hidden(entry: &HiddenWindow) -> Result<RestoreOutcome, RestoreFailure> {
    if let Some(reason @ (RestoreFailure::Gone | RestoreFailure::Identity(_))) = &entry.failure {
        return Err(reason.clone());
    }
    if probe_hidden(entry)? == Visibility::Visible {
        return Ok(RestoreOutcome::AlreadyVisible);
    }
    // SW_HIDE preserves the WS_MINIMIZE / WS_MAXIMIZE bits. Reveal that live
    // state, including any changes made by Windows or the owner while hidden.
    let flags = SWP_SHOWWINDOW
        | SWP_NOMOVE
        | SWP_NOSIZE
        | SWP_NOACTIVATE
        | SWP_NOZORDER
        | SWP_NOOWNERZORDER;
    unsafe { SetWindowPos(entry.hwnd, 0, 0, 0, 0, 0, flags) };
    match probe_hidden(entry)? {
        Visibility::Visible => Ok(RestoreOutcome::Restored),
        Visibility::Hidden => Err(RestoreFailure::Denied("window is still hidden".into())),
    }
}

pub fn restore_batch(entries: &[HiddenWindow], activate: bool) -> RestoreReport {
    let mut report = RestoreReport::default();
    for entry in entries {
        match restore_hidden(entry) {
            Ok(RestoreOutcome::Restored) => {
                if activate && entries.len() == 1 {
                    // Only the explicit tray action requests foreground activation.
                    unsafe {
                        if IsIconic(entry.hwnd) != 0 {
                            ShowWindow(entry.hwnd, SW_RESTORE);
                        }
                        SetForegroundWindow(entry.hwnd);
                    }
                }
                report.restored.push(entry.clone());
            }
            Ok(RestoreOutcome::AlreadyVisible) => report.already_visible.push(entry.id()),
            Err(failure) => report.failed.push((entry.clone(), failure)),
        }
    }
    report
}
