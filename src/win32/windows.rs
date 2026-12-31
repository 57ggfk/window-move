use super::ffi::{
    raw_to_rect, CloseHandle, EnumWindows, GetMonitorInfoW, GetWindowLongPtrW, GetWindowPlacement,
    GetWindowRect, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IsIconic,
    IsWindowVisible, IsZoomed, MonitorFromRect, MonitorFromWindow, MonitorInfo, NativePlacement,
    OpenProcess, QueryFullProcessImageNameW, RawRect, GWL_EXSTYLE, WS_EX_TOPMOST,
};
use crate::ignore::{is_ignored, IgnoreRule};
use crate::model::{Screen, WindowInfo, WindowPlacement, WindowState, WindowTarget, HWND};
use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::mem;
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;

pub fn is_current(target: WindowTarget) -> bool {
    unsafe { IsWindowVisible(target.hwnd) != 0 && window_pid(target.hwnd) == Some(target.pid) }
}

/// GetTopWindow starts at the front. EnumWindows supplies membership only.
pub(crate) fn window_z_order(windows: &[WindowInfo]) -> Option<Vec<WindowTarget>> {
    const GW_HWNDNEXT: u32 = 2;
    let mut previous = 0;
    let chain = std::iter::from_fn(|| {
        previous = unsafe {
            if previous == 0 {
                super::ffi::GetTopWindow(0)
            } else {
                super::ffi::GetWindow(previous, GW_HWNDNEXT)
            }
        };
        (previous != 0).then_some(previous)
    });
    filtered_z_order(windows.iter().map(WindowInfo::target), chain, is_current)
}

fn filtered_z_order(
    targets: impl Iterator<Item = WindowTarget>,
    chain: impl Iterator<Item = HWND>,
    current: impl Fn(WindowTarget) -> bool,
) -> Option<Vec<WindowTarget>> {
    // Destruction or reparenting while walking the desktop can break the chain.
    const MAX_STEPS: usize = 16_384;
    let mut pending = HashMap::new();
    for target in targets {
        if pending.insert(target.hwnd, target).is_some() {
            return None;
        }
    }
    let mut order = Vec::with_capacity(pending.len());
    if pending.is_empty() {
        return Some(order);
    }
    let mut seen = HashSet::new();
    for hwnd in chain.take(MAX_STEPS) {
        if hwnd == 0 || !seen.insert(hwnd) {
            break;
        }
        if let Some(target) = pending.remove(&hwnd) {
            if !current(target) {
                return None;
            }
            order.push(target);
            if pending.is_empty() {
                return Some(order);
            }
        }
    }
    None
}

#[test]
fn z_chain_rejects_cycles_truncation_and_reuse() {
    let a = WindowTarget { hwnd: 1, pid: 7 };
    let b = WindowTarget { hwnd: 2, pid: 8 };
    let sample =
        |chain: &[usize]| filtered_z_order([a, b].into_iter(), chain.iter().copied(), |_| true);
    assert_eq!(sample(&[8, 2, 11, 1]), Some(vec![b, a]));
    assert_eq!(sample(&[1, 0, 2]), None);
    assert_eq!(sample(&[1, 3, 1, 2]), None);
    assert_eq!(sample(&[2]), None);
    assert_eq!(
        filtered_z_order([a, b].into_iter(), [1, 2].into_iter(), |t| t.pid == 7),
        None
    );
    assert_eq!(filtered_z_order([a].into_iter(), 2.., |_| true), None);
}

/// A document can be renamed between a desktop snapshot and an action.
pub(crate) fn is_managed(win: &WindowInfo, rules: &[IgnoreRule]) -> bool {
    if !is_current(win.target()) || is_ignored(win, rules) {
        return false;
    }
    if !rules
        .iter()
        .any(|rule| matches!(rule, IgnoreRule::Title(_) | IgnoreRule::Window { .. }))
    {
        return true;
    }
    let current = WindowInfo {
        title: unsafe { window_title(win.hwnd) },
        ..win.clone()
    };
    !current.title.is_empty() && !is_ignored(&current, rules)
}

// A cloaked top-level surface can still have WS_VISIBLE and a title.
// Ownership alone does not distinguish these surfaces from real dialogs.
pub(super) fn is_cloaked(hwnd: HWND) -> bool {
    const DWMWA_CLOAKED: u32 = 14;
    let mut flags = 0u32;
    let status = unsafe {
        super::ffi::DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            (&mut flags as *mut u32).cast(),
            size_of::<u32>() as u32,
        )
    };
    status >= 0 && flags != 0
}

pub(super) unsafe fn window_title(hwnd: HWND) -> String {
    let len = GetWindowTextLengthW(hwnd).max(0) as usize;
    let mut buf = vec![0u16; len + 1];
    let n = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
    if n <= 0 {
        String::new()
    } else {
        OsString::from_wide(&buf[..n as usize])
            .to_string_lossy()
            .into_owned()
    }
}

pub(super) fn window_pid(hwnd: HWND) -> Option<u32> {
    let mut pid = 0;
    let thread = unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
    (thread != 0 && pid != 0).then_some(pid)
}

pub(super) unsafe fn process_path(pid: u32) -> Option<Vec<u16>> {
    let process = OpenProcess(0x1000, 0, pid);
    if process.is_null() {
        return None;
    }
    let mut path = vec![0u16; 32768];
    let mut size = path.len() as u32;
    let ok = QueryFullProcessImageNameW(process, 0, path.as_mut_ptr(), &mut size);
    CloseHandle(process);
    if ok == 0 || size == 0 || size as usize >= path.len() {
        return None;
    }
    path.truncate(size as usize);
    Some(path)
}

pub(crate) fn is_resizable(hwnd: HWND) -> bool {
    const GWL_STYLE: i32 = -16;
    const WS_THICKFRAME: isize = 0x0004_0000;
    // GetWindowLongPtrW returns zero on failure. Treat that as move-only.
    unsafe { GetWindowLongPtrW(hwnd, GWL_STYLE) & WS_THICKFRAME != 0 }
}

pub(super) fn uses_workspace(hwnd: HWND) -> bool {
    const WS_EX_TOOLWINDOW: isize = 0x80;
    unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) & WS_EX_TOOLWINDOW == 0 }
}

pub fn window_placement(hwnd: HWND) -> Option<WindowPlacement> {
    unsafe {
        let mut rect: RawRect = mem::zeroed();
        if IsWindowVisible(hwnd) == 0 {
            return None;
        }
        let state = if IsIconic(hwnd) != 0 {
            WindowState::Minimized
        } else if IsZoomed(hwnd) != 0 {
            WindowState::Maximized
        } else {
            WindowState::Normal
        };
        let mut monitor = MonitorFromWindow(hwnd, 2);
        // An iconic GetWindowRect is a shell sentinel. Keep the monitor even
        // when the app cannot supply a usable restore rectangle.
        if state == WindowState::Minimized {
            let mut placement: NativePlacement = mem::zeroed();
            placement.length = mem::size_of::<NativePlacement>() as u32;
            let mut info: MonitorInfo = mem::zeroed();
            info.cb_size = mem::size_of::<MonitorInfo>() as u32;
            let normal = GetWindowPlacement(hwnd, &mut placement) != 0;
            let raw = placement.normal_position;
            if normal && raw_to_rect(raw).valid_restore_bounds() {
                // A new restore location can be on another monitor while the
                // shell still remembers where the window was minimized.
                if GetMonitorInfoW(monitor, &mut info) == 0
                    || !raw_to_rect(raw).intersects(&raw_to_rect(info.monitor_rect))
                {
                    monitor = MonitorFromRect(&raw, 2);
                    if GetMonitorInfoW(monitor, &mut info) == 0 {
                        return None;
                    }
                }
                rect = raw;
                if uses_workspace(hwnd) {
                    let x = info.work_rect.left - info.monitor_rect.left;
                    let y = info.work_rect.top - info.monitor_rect.top;
                    rect.left += x;
                    rect.right += x;
                    rect.top += y;
                    rect.bottom += y;
                }
            }
        } else if GetWindowRect(hwnd, &mut rect) == 0 {
            return None;
        }
        Some(WindowPlacement {
            rect: raw_to_rect(rect),
            monitor: monitor as usize,
            state,
            topmost: GetWindowLongPtrW(hwnd, GWL_EXSTYLE) & WS_EX_TOPMOST != 0,
        })
    }
}

unsafe extern "system" fn window_cb(hwnd: HWND, data: isize) -> i32 {
    let ctx = &mut *(data as *mut (Vec<Screen>, HWND, Vec<WindowInfo>, Vec<IgnoreRule>));
    if hwnd == ctx.1 || GetWindowTextLengthW(hwnd) <= 0 {
        return 1;
    }
    let Some(pid) = window_pid(hwnd) else {
        return 1;
    };
    let Some(placement) = window_placement(hwnd) else {
        return 1;
    };
    if placement.state != WindowState::Minimized && is_cloaked(hwnd) {
        return 1;
    }
    let title = window_title(hwnd);
    if title.is_empty()
        || (placement.state != WindowState::Minimized
            && (placement.rect.width() <= 1 || placement.rect.height() <= 1))
    {
        return 1;
    }
    let program = if let Some(path) = process_path(pid) {
        PathBuf::from(OsString::from_wide(&path))
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    } else {
        String::from("Unknown")
    };
    // Exclude common shell surfaces and tooltips which otherwise clutter the overview.
    let lower = title.to_lowercase();
    if lower.starts_with("window move")
        || lower.starts_with("window-move")
        || lower.starts_with("window_move")
        || [
            "program manager",
            "start",
            "search",
            "notification center",
            "tooltip",
        ]
        .iter()
        .any(|s| lower == *s)
    {
        return 1;
    }
    ctx.2.push(WindowInfo {
        hwnd,
        pid,
        title,
        program,
        screen: placement.screen_index(&ctx.0),
        rect: placement.rect,
        state: placement.state,
        topmost: placement.topmost,
    });
    1
}

/// Enumerate visible top-level windows, excluding `exclude` (the manager itself).
pub fn enumerate_windows(exclude: HWND, screens: &[Screen]) -> Vec<WindowInfo> {
    enumerate_windows_excluding(exclude, screens, &[])
}

/// Enumerate visible top-level windows, omitting those matched by `rules`.
pub fn enumerate_windows_excluding(
    exclude: HWND,
    screens: &[Screen],
    rules: &[IgnoreRule],
) -> Vec<WindowInfo> {
    let mut ctx: (Vec<Screen>, HWND, Vec<WindowInfo>, Vec<IgnoreRule>) =
        (screens.to_vec(), exclude, Vec::new(), rules.to_vec());
    unsafe {
        EnumWindows(Some(window_cb), &mut ctx as *mut _ as isize);
    }
    ctx.2
        .into_iter()
        .filter(|win| !is_ignored(win, rules))
        .collect()
}
