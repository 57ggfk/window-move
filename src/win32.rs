//! Windows 10/11 native core: screen and window enumeration, moving, actions.
//!
//! This is the platform layer shared by the iced GUI and the CLI. It is kept
//! dependency-free (hand-rolled `extern "system"`) so it can be unit-tested and
//! reused without pulling a GUI runtime into the CLI path.

use std::ffi::{c_void, OsString};
use std::mem;
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;

/// A raw window handle stored as a usize for easy `Clone`/`Send`/comparison.
pub type HWND = usize;
type HMONITOR = *mut c_void;
type HDC = *mut c_void;

/// Integer rectangle in virtual-screen coordinates.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[repr(C)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    pub fn width(&self) -> i32 {
        self.right - self.left
    }
    pub fn height(&self) -> i32 {
        self.bottom - self.top
    }
    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }
}

/// A physical display (monitor). 屏幕 = physical display, never a virtual desktop.
#[derive(Clone, Debug, PartialEq)]
pub struct Screen {
    pub monitor: usize,
    pub rect: Rect,
    pub primary: bool,
    pub dpi: u32,
}

impl Screen {
    /// Resolution in physical pixels.
    pub fn resolution(&self) -> (i32, i32) {
        (self.rect.width(), self.rect.height())
    }
    /// Scale factor relative to 96 DPI, rounded to a common percentage.
    pub fn scale_percent(&self) -> u32 {
        ((self.dpi as u64 * 100 / 96) as u32).max(100)
    }
}

/// A visible top-level window.
#[derive(Clone, Debug, PartialEq)]
pub struct WindowInfo {
    pub hwnd: HWND,
    pub pid: u32,
    pub title: String,
    pub program: String,
    pub screen: usize,
    pub rect: Rect,
    pub state: WindowState,
    pub topmost: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WindowTarget {
    pub hwnd: HWND,
    pub pid: u32,
}

impl WindowInfo {
    pub fn target(&self) -> WindowTarget {
        WindowTarget {
            hwnd: self.hwnd,
            pid: self.pid,
        }
    }
}

impl WindowTarget {
    pub fn is_current(self) -> bool {
        unsafe { IsWindowVisible(self.hwnd) != 0 && window_pid(self.hwnd) == Some(self.pid) }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowPlacement {
    pub rect: Rect,
    pub monitor: usize,
    pub state: WindowState,
    pub topmost: bool,
}

impl WindowPlacement {
    pub fn screen_index(self, screens: &[Screen]) -> usize {
        screens
            .iter()
            .position(|screen| screen.monitor == self.monitor)
            .unwrap_or(0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowState {
    Normal,
    Minimized,
    Maximized,
}

impl WindowState {
    pub fn as_str(&self) -> &'static str {
        match self {
            WindowState::Normal => "normal",
            WindowState::Minimized => "minimized",
            WindowState::Maximized => "maximized",
        }
    }
}

/// Window operations supported by the manager.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowAction {
    Minimize,
    Restore,
    Maximize,
    ToggleTopmost,
    Close,
    Activate,
}

#[repr(C)]
struct RawRect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[repr(C)]
struct MonitorInfo {
    cb_size: u32,
    monitor_rect: RawRect,
    work_rect: RawRect,
    flags: u32,
}

#[link(name = "user32")]
extern "system" {
    fn EnumDisplayMonitors(
        dc: HDC,
        clip: *const RawRect,
        callback: Option<unsafe extern "system" fn(HMONITOR, HDC, *mut RawRect, isize) -> i32>,
        data: isize,
    ) -> i32;
    fn GetMonitorInfoW(monitor: HMONITOR, info: *mut MonitorInfo) -> i32;
    fn EnumWindows(
        callback: Option<unsafe extern "system" fn(HWND, isize) -> i32>,
        data: isize,
    ) -> i32;
    fn IsWindowVisible(hwnd: HWND) -> i32;
    fn GetWindowTextLengthW(hwnd: HWND) -> i32;
    fn GetWindowTextW(hwnd: HWND, text: *mut u16, max: i32) -> i32;
    fn GetWindowRect(hwnd: HWND, rect: *mut RawRect) -> i32;
    fn MonitorFromWindow(hwnd: HWND, flags: u32) -> HMONITOR;
    fn GetWindowThreadProcessId(hwnd: HWND, pid: *mut u32) -> u32;
    fn IsIconic(hwnd: HWND) -> i32;
    fn IsZoomed(hwnd: HWND) -> i32;
    fn IsWindow(hwnd: HWND) -> i32;
    fn SetWindowPos(hwnd: HWND, after: HWND, x: i32, y: i32, cx: i32, cy: i32, flags: u32) -> i32;
    fn ShowWindow(hwnd: HWND, command: i32) -> i32;
    fn PostMessageW(hwnd: HWND, message: u32, wparam: usize, lparam: isize) -> i32;
    fn GetWindowLongPtrW(hwnd: HWND, index: i32) -> isize;
    fn SetForegroundWindow(hwnd: HWND) -> i32;
    fn GetForegroundWindow() -> HWND;
    fn GetActiveWindow() -> HWND;
    fn GetFocus() -> HWND;
    fn PrintWindow(hwnd: HWND, hdc: *mut c_void, flags: u32) -> i32;
    fn GetSystemMetrics(index: i32) -> i32;
    fn LoadImageW(
        instance: usize,
        name: *const u16,
        kind: u32,
        width: i32,
        height: i32,
        flags: u32,
    ) -> usize;
    fn SendMessageW(hwnd: HWND, message: u32, wparam: usize, lparam: isize) -> isize;
    fn SendMessageTimeoutW(
        hwnd: HWND,
        message: u32,
        wparam: usize,
        lparam: isize,
        flags: u32,
        timeout: u32,
        result: *mut usize,
    ) -> isize;
    #[cfg_attr(target_pointer_width = "32", link_name = "GetClassLongW")]
    fn GetClassLongPtrW(hwnd: HWND, index: i32) -> usize;
    fn DrawIconEx(
        dc: HDC,
        left: i32,
        top: i32,
        icon: usize,
        width: i32,
        height: i32,
        step: u32,
        brush: *mut c_void,
        flags: u32,
    ) -> i32;
    fn DestroyIcon(icon: usize) -> i32;
}

#[link(name = "shell32")]
extern "system" {
    fn ExtractIconExW(
        path: *const u16,
        index: i32,
        large: *mut usize,
        small: *mut usize,
        count: u32,
    ) -> u32;
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateCompatibleDC(dc: HDC) -> HDC;
    fn CreateDIBSection(
        dc: HDC,
        info: *const BitmapInfoHeader,
        usage: u32,
        bits: *mut *mut u8,
        section: *mut c_void,
        offset: u32,
    ) -> *mut c_void;
    fn SelectObject(dc: HDC, object: *mut c_void) -> *mut c_void;
    fn DeleteObject(object: *mut c_void) -> i32;
    fn DeleteDC(dc: HDC) -> i32;
    fn GetStockObject(index: i32) -> *mut c_void;
    fn GdiFlush() -> i32;
    fn SetStretchBltMode(dc: HDC, mode: i32) -> i32;
    fn SetBrushOrgEx(dc: HDC, left: i32, top: i32, previous: *mut c_void) -> i32;
    fn StretchBlt(
        target: HDC,
        left: i32,
        top: i32,
        width: i32,
        height: i32,
        source: HDC,
        source_left: i32,
        source_top: i32,
        source_width: i32,
        source_height: i32,
        operation: u32,
    ) -> i32;
}

#[repr(C)]
struct BitmapInfoHeader {
    size: u32,
    width: i32,
    height: i32,
    planes: u16,
    bit_count: u16,
    compression: u32,
    size_image: u32,
    x_pels_per_meter: i32,
    y_pels_per_meter: i32,
    clr_used: u32,
    clr_important: u32,
}

const WM_GETICON: u32 = 0x007f;
const SMTO_ABORTIFHUNG: u32 = 0x0002;
const GCLP_HICON: i32 = -14;
const GCLP_HICONSM: i32 = -34;
const DI_NORMAL: u32 = 0x0003;
const WHITE_BRUSH: i32 = 0;
const HALFTONE: i32 = 4;
const SRCCOPY: u32 = 0x00cc0020;
pub const ICON_SIZE: i32 = 32;

#[link(name = "kernel32")]
extern "system" {
    fn AttachConsole(process_id: u32) -> i32;
    fn GetModuleHandleW(name: *const u16) -> usize;
    fn GetProcAddress(module: usize, name: *const std::ffi::c_char) -> *const c_void;
    fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut c_void;
    fn CloseHandle(handle: *mut c_void) -> i32;
    fn QueryFullProcessImageNameW(
        process: *mut c_void,
        flags: u32,
        name: *mut u16,
        size: *mut u32,
    ) -> i32;
}

type WindowDpi = unsafe extern "system" fn(HWND) -> u32;
type MetricForDpi = unsafe extern "system" fn(i32, u32) -> i32;

fn icon_sizes(
    hwnd: HWND,
    window_dpi: Option<WindowDpi>,
    metric_for_dpi: Option<MetricForDpi>,
    system_metric: unsafe extern "system" fn(i32) -> i32,
) -> [i32; 2] {
    const SM_CXSMICON: i32 = 49;
    const SM_CXICON: i32 = 11;
    let metrics = [SM_CXSMICON, SM_CXICON];
    let fallback = || metrics.map(|index| unsafe { system_metric(index) });
    let (Some(get_dpi), Some(get_metric)) = (window_dpi, metric_for_dpi) else {
        return fallback();
    };
    let dpi = unsafe { get_dpi(hwnd) };
    if dpi == 0 {
        return fallback();
    }
    let sizes = metrics.map(|index| unsafe { get_metric(index, dpi) });
    if sizes.iter().any(|&size| size <= 0) {
        return fallback();
    }
    sizes
}

// Both exports arrived in Windows 10 1607. Static imports would also prevent
// CLI commands from starting on older builds. USER32 is already linked.
fn manager_icon_sizes(hwnd: HWND) -> [i32; 2] {
    let name: Vec<_> = "user32.dll\0".encode_utf16().collect();
    let user32 = unsafe { GetModuleHandleW(name.as_ptr()) };
    if user32 == 0 {
        return icon_sizes(hwnd, None, None, GetSystemMetrics);
    }
    // SAFETY: Each export matches its system ABI signature. A missing symbol
    // is null, represented by None for an optional function pointer.
    unsafe {
        let dpi = GetProcAddress(user32, c"GetDpiForWindow".as_ptr());
        let metric = GetProcAddress(user32, c"GetSystemMetricsForDpi".as_ptr());
        icon_sizes(
            hwnd,
            std::mem::transmute::<*const c_void, Option<WindowDpi>>(dpi),
            std::mem::transmute::<*const c_void, Option<MetricForDpi>>(metric),
            GetSystemMetrics,
        )
    }
}

// iced's window icon alone only sets ICON_SMALL on Windows.
pub fn set_manager_icons(hwnd: HWND) {
    const APP_ICON: *const u16 = 1 as *const u16; // winresource::set_icon
    const IMAGE_ICON: u32 = 1;
    const LR_SHARED: u32 = 0x8000;
    const WM_SETICON: u32 = 0x0080;
    const ICON_SMALL: usize = 0;
    const ICON_BIG: usize = 1;

    unsafe {
        let module = GetModuleHandleW(std::ptr::null());
        for (kind, size) in [ICON_SMALL, ICON_BIG]
            .into_iter()
            .zip(manager_icon_sizes(hwnd))
        {
            if size <= 0 {
                continue;
            }
            // Windows owns the shared handles for the lifetime of the module.
            let icon = LoadImageW(module, APP_ICON, IMAGE_ICON, size, size, LR_SHARED);
            if icon != 0 {
                SendMessageW(hwnd, WM_SETICON, kind, icon as isize);
            }
        }
    }
}

pub fn attach_parent_console() {
    const ATTACH_PARENT_PROCESS: u32 = u32::MAX;
    unsafe {
        AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

#[link(name = "shcore")]
extern "system" {
    fn GetDpiForMonitor(monitor: HMONITOR, kind: i32, x: *mut u32, y: *mut u32) -> i32;
}

const MONITORINFOF_PRIMARY: u32 = 1;
const SWP_NOZORDER: u32 = 0x0004;
const SWP_NOACTIVATE: u32 = 0x0010;
const SW_RESTORE: i32 = 9;
const SW_MINIMIZE: i32 = 6;
const SW_MAXIMIZE: i32 = 3;
const WM_CLOSE: u32 = 0x0010;
const GWL_EXSTYLE: i32 = -20;
const WS_EX_TOPMOST: isize = 0x00000008;
const HWND_TOPMOST: HWND = -1isize as HWND;
const HWND_NOTOPMOST: HWND = -2isize as HWND;
const PW_RENDERFULLCONTENT: u32 = 0x00000002;
const DIB_RGB_COLORS: u32 = 0;

fn raw_to_rect(r: RawRect) -> Rect {
    Rect {
        left: r.left,
        top: r.top,
        right: r.right,
        bottom: r.bottom,
    }
}

unsafe fn window_title(hwnd: HWND) -> String {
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

fn window_pid(hwnd: HWND) -> Option<u32> {
    let mut pid = 0;
    let thread = unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
    (thread != 0 && pid != 0).then_some(pid)
}

unsafe fn process_path(pid: u32) -> Option<Vec<u16>> {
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

unsafe extern "system" fn monitor_cb(
    monitor: HMONITOR,
    _dc: HDC,
    _rect: *mut RawRect,
    data: isize,
) -> i32 {
    let screens = &mut *(data as *mut Vec<Screen>);
    let mut info: MonitorInfo = mem::zeroed();
    info.cb_size = mem::size_of::<MonitorInfo>() as u32;
    if GetMonitorInfoW(monitor, &mut info) != 0 {
        let mut dx = 96;
        let mut dy = 96;
        let dpi = if GetDpiForMonitor(monitor, 0, &mut dx, &mut dy) == 0 {
            dx
        } else {
            96
        };
        screens.push(Screen {
            monitor: monitor as usize,
            rect: raw_to_rect(info.monitor_rect),
            primary: info.flags & MONITORINFOF_PRIMARY != 0,
            dpi,
        });
    }
    1
}
pub fn enumerate_screens() -> std::io::Result<Vec<Screen>> {
    let mut screens: Vec<Screen> = Vec::new();
    unsafe {
        if EnumDisplayMonitors(
            std::ptr::null_mut(),
            std::ptr::null(),
            Some(monitor_cb),
            &mut screens as *mut _ as isize,
        ) == 0
        {
            return Err(std::io::Error::last_os_error());
        }
    }
    Ok(screens)
}

pub fn window_placement(hwnd: HWND) -> Option<WindowPlacement> {
    unsafe {
        let mut rect: RawRect = mem::zeroed();
        if IsWindowVisible(hwnd) == 0 || GetWindowRect(hwnd, &mut rect) == 0 {
            return None;
        }
        let state = if IsIconic(hwnd) != 0 {
            WindowState::Minimized
        } else if IsZoomed(hwnd) != 0 {
            WindowState::Maximized
        } else {
            WindowState::Normal
        };
        Some(WindowPlacement {
            rect: raw_to_rect(rect),
            monitor: MonitorFromWindow(hwnd, 2) as usize,
            state,
            topmost: GetWindowLongPtrW(hwnd, GWL_EXSTYLE) & WS_EX_TOPMOST != 0,
        })
    }
}

unsafe extern "system" fn window_cb(hwnd: HWND, data: isize) -> i32 {
    let ctx = &mut *(data as *mut (Vec<Screen>, HWND, Vec<WindowInfo>));
    if hwnd == ctx.1 || GetWindowTextLengthW(hwnd) <= 0 {
        return 1;
    }
    let Some(pid) = window_pid(hwnd) else {
        return 1;
    };
    let Some(placement) = window_placement(hwnd) else {
        return 1;
    };
    let title = window_title(hwnd);
    if title.is_empty() || placement.rect.width() <= 1 || placement.rect.height() <= 1 {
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
    let mut ctx: (Vec<Screen>, HWND, Vec<WindowInfo>) = (screens.to_vec(), exclude, Vec::new());
    unsafe {
        EnumWindows(Some(window_cb), &mut ctx as *mut _ as isize);
    }
    ctx.2
}

fn restore_and_get_rect(hwnd: HWND) -> std::io::Result<Rect> {
    unsafe {
        if IsWindow(hwnd) == 0 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "stale window handle",
            ));
        }
        if IsIconic(hwnd) != 0 || IsZoomed(hwnd) != 0 {
            ShowWindow(hwnd, SW_RESTORE);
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

/// Resolve the target against the actual restored size before positioning the window.
pub fn move_window_with(
    hwnd: HWND,
    position: &dyn Fn(Rect) -> (i32, i32),
) -> std::io::Result<WindowPlacement> {
    let rect = restore_and_get_rect(hwnd)?;
    let (x, y) = position(rect);
    let (width, height) = (rect.width(), rect.height());
    unsafe {
        if SetWindowPos(hwnd, 0, x, y, width, height, SWP_NOZORDER | SWP_NOACTIVATE) == 0 {
            return Err(std::io::Error::last_os_error());
        }
    }
    window_placement(hwnd).ok_or_else(|| std::io::Error::other("cannot read window after move"))
}

/// Move a window to the center of a physical screen.
pub fn move_window_to_screen(
    hwnd: HWND,
    screen_index: usize,
    screens: &[Screen],
) -> std::io::Result<Rect> {
    let screen = screens.get(screen_index).ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "screen index out of range",
        )
    })?;
    if unsafe { IsWindow(hwnd) } == 0 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "stale window handle",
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
    const SWP_NOSIZE: u32 = 0x0001;
    const SWP_NOMOVE: u32 = 0x0002;
    unsafe {
        if IsWindow(hwnd) == 0 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "stale window handle",
            ));
        }
        let lower_title = window_title(hwnd).to_lowercase();
        if lower_title.starts_with("window move")
            || lower_title.starts_with("window-move")
            || lower_title.starts_with("window_move")
        {
            return Err(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "manager window actions are disabled",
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
                    return Err(std::io::Error::other("could not verify topmost change"));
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
                        "Windows 拒绝激活目标窗口",
                    ));
                }
            }
        }
    }
    Ok(())
}

// --- Pure layout geometry (testable without a live desktop) -----------------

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

/// Whether a window matches a keyword query (program/title/handle/screen).
pub fn window_matches_query(win: &WindowInfo, query: &str) -> bool {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return true;
    }
    let haystack = format!(
        "{} {} {:#x} screen {}", // handle hex + human screen
        win.program,
        win.title,
        win.hwnd,
        win.screen + 1
    )
    .to_lowercase();
    // Chinese screen label support.
    let haystack = format!("{haystack} 屏幕 {}", win.screen + 1);
    haystack.contains(&q)
}

struct Surface {
    dc: HDC,
    bitmap: *mut c_void,
    previous: *mut c_void,
    bits: *mut u8,
    width: i32,
    height: i32,
}

impl Surface {
    fn new(width: i32, height: i32) -> Option<Self> {
        if width <= 0 || height <= 0 || i64::from(width) * i64::from(height) > 4096 * 8192 {
            return None;
        }
        unsafe {
            let dc = CreateCompatibleDC(std::ptr::null_mut());
            if dc.is_null() {
                return None;
            }
            let mut info: BitmapInfoHeader = mem::zeroed();
            info.size = mem::size_of::<BitmapInfoHeader>() as u32;
            info.width = width;
            info.height = -height;
            info.planes = 1;
            info.bit_count = 32;
            let mut bits = std::ptr::null_mut();
            let bitmap = CreateDIBSection(
                dc,
                &info,
                DIB_RGB_COLORS,
                &mut bits,
                std::ptr::null_mut(),
                0,
            );
            if bitmap.is_null() {
                DeleteDC(dc);
                return None;
            }
            let previous = SelectObject(dc, bitmap);
            if previous.is_null() {
                DeleteObject(bitmap);
                DeleteDC(dc);
                return None;
            }
            Some(Self {
                dc,
                bitmap,
                previous,
                bits,
                width,
                height,
            })
        }
    }

    fn pixels(&self) -> Option<Vec<u8>> {
        unsafe {
            if GdiFlush() == 0 {
                return None;
            }
            let len = (self.width * self.height * 4) as usize;
            Some(std::slice::from_raw_parts(self.bits, len).to_vec())
        }
    }

    fn thumbnail(&self, max_width: i32) -> Option<(u32, u32, Vec<u8>)> {
        if self.width <= max_width {
            return Some((self.width as u32, self.height as u32, self.pixels()?));
        }
        let height = ((self.height * max_width + self.width / 2) / self.width).max(1);
        let output = Self::new(max_width, height)?;
        unsafe {
            SetStretchBltMode(output.dc, HALFTONE);
            SetBrushOrgEx(output.dc, 0, 0, std::ptr::null_mut());
            if StretchBlt(
                output.dc,
                0,
                0,
                max_width,
                height,
                self.dc,
                0,
                0,
                self.width,
                self.height,
                SRCCOPY,
            ) == 0
            {
                return None;
            }
        }
        Some((max_width as u32, height as u32, output.pixels()?))
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.previous);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}

pub fn capture_window(hwnd: HWND, max_width: i32) -> Option<(u32, u32, Vec<u8>)> {
    unsafe {
        let mut rect: RawRect = mem::zeroed();
        if IsIconic(hwnd) != 0 || GetWindowRect(hwnd, &mut rect) == 0 {
            return None;
        }
        let rect = raw_to_rect(rect);
        let surface = Surface::new(rect.width(), rect.height())?;
        if PrintWindow(hwnd, surface.dc, PW_RENDERFULLCONTENT) == 0 {
            return None;
        }
        let thumbnail = surface.thumbnail(max_width.max(1))?;
        if thumbnail
            .2
            .chunks_exact(4)
            .any(|pixel| pixel[..3] != [0, 0, 0])
        {
            Some(thumbnail)
        } else {
            None
        }
    }
}

fn draw_icon(icon: usize) -> Option<Vec<u8>> {
    if icon == 0 {
        return None;
    }
    let surface = Surface::new(ICON_SIZE, ICON_SIZE)?;
    unsafe {
        let brush = GetStockObject(WHITE_BRUSH);
        if DrawIconEx(
            surface.dc, 0, 0, icon, ICON_SIZE, ICON_SIZE, 0, brush, DI_NORMAL,
        ) == 0
        {
            return None;
        }
    }
    let mut pixels = surface.pixels()?;
    for pixel in pixels.chunks_exact_mut(4) {
        pixel.swap(0, 2);
        pixel[3] = 255;
    }
    Some(pixels)
}

pub fn window_icon(hwnd: HWND) -> Option<Vec<u8>> {
    unsafe {
        let mut icon = 0;
        for kind in [1, 2, 0] {
            if SendMessageTimeoutW(hwnd, WM_GETICON, kind, 0, SMTO_ABORTIFHUNG, 100, &mut icon) == 0
            {
                break;
            }
            if let Some(pixels) = draw_icon(icon) {
                return Some(pixels);
            }
        }
        for index in [GCLP_HICON, GCLP_HICONSM] {
            if let Some(pixels) = draw_icon(GetClassLongPtrW(hwnd, index)) {
                return Some(pixels);
            }
        }
        let mut path = process_path(window_pid(hwnd)?)?;
        path.push(0);
        let mut owned_icon = 0;
        if ExtractIconExW(path.as_ptr(), 0, &mut owned_icon, std::ptr::null_mut(), 1) != 1 {
            return None;
        }
        let pixels = draw_icon(owned_icon);
        DestroyIcon(owned_icon);
        pixels
    }
}

pub fn layout_draw_order<'a>(windows: &'a [WindowInfo], query: &str) -> Vec<&'a WindowInfo> {
    let mut ordered: Vec<&WindowInfo> = windows.iter().collect();
    ordered.sort_by_key(|w| window_matches_query(w, query));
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

#[cfg(test)]
mod tests {
    use super::*;

    extern "system" fn test_dpi(hwnd: HWND) -> u32 {
        if hwnd == 1 {
            144
        } else {
            0
        }
    }

    extern "system" fn test_metric(index: i32, dpi: u32) -> i32 {
        match (index, dpi) {
            (49, 144) => 24,
            (11, 144) => 48,
            // A zero DPI must trigger fallback even if a metric looks usable.
            (_, 0) => 99,
            _ => 0,
        }
    }

    extern "system" fn legacy_metric(index: i32) -> i32 {
        match index {
            49 => 16,
            11 => 32,
            _ => 0,
        }
    }

    #[test]
    fn manager_icons_use_window_dpi_when_both_apis_are_available() {
        assert_eq!(
            icon_sizes(1, Some(test_dpi), Some(test_metric), legacy_metric),
            [24, 48]
        );
    }

    #[test]
    fn manager_icons_fall_back_when_either_api_is_missing() {
        assert_eq!(icon_sizes(1, None, None, legacy_metric), [16, 32]);
        assert_eq!(icon_sizes(1, Some(test_dpi), None, legacy_metric), [16, 32]);
        assert_eq!(
            icon_sizes(1, None, Some(test_metric), legacy_metric),
            [16, 32]
        );
    }

    #[test]
    fn manager_icons_fall_back_as_a_pair_on_invalid_results() {
        extern "system" fn invalid_small(index: i32, _: u32) -> i32 {
            if index == 49 {
                0
            } else {
                48
            }
        }
        extern "system" fn invalid_large(index: i32, _: u32) -> i32 {
            if index == 11 {
                -1
            } else {
                24
            }
        }
        assert_eq!(
            icon_sizes(0, Some(test_dpi), Some(test_metric), legacy_metric),
            [16, 32]
        );
        for invalid in [invalid_small, invalid_large] {
            assert_eq!(
                icon_sizes(1, Some(test_dpi), Some(invalid), legacy_metric),
                [16, 32]
            );
        }
    }

    #[test]
    fn thumbnail_preserves_all_four_corners() {
        let source = Surface::new(800, 400).unwrap();
        let pixels = unsafe { std::slice::from_raw_parts_mut(source.bits, 800 * 400 * 4) };
        let colors = [[255, 0, 0], [0, 255, 0], [0, 0, 255], [255, 255, 255]];
        for (index, pixel) in pixels.chunks_exact_mut(4).enumerate() {
            let quadrant = (index / 800 / 200) * 2 + index % 800 / 400;
            pixel[..3].copy_from_slice(&colors[quadrant]);
        }
        let (width, height, scaled) = source.thumbnail(320).unwrap();
        assert_eq!((width, height), (320, 160));
        for (index, color) in [0, 319, 159 * 320, 160 * 320 - 1].into_iter().zip(colors) {
            assert_eq!(&scaled[index * 4..index * 4 + 3], &color);
        }
    }

    fn screen(left: i32, top: i32, right: i32, bottom: i32, primary: bool) -> Screen {
        Screen {
            monitor: left as usize,
            rect: Rect {
                left,
                top,
                right,
                bottom,
            },
            primary,
            dpi: 96,
        }
    }

    fn win(
        hwnd: usize,
        title: &str,
        screen: usize,
        left: i32,
        top: i32,
        w: i32,
        h: i32,
    ) -> WindowInfo {
        WindowInfo {
            hwnd,
            pid: 1,
            title: title.into(),
            program: "app.exe".into(),
            screen,
            rect: Rect {
                left,
                top,
                right: left + w,
                bottom: top + h,
            },
            state: WindowState::Normal,
            topmost: false,
        }
    }

    #[test]
    fn portrait_stacks_screens_and_scales_to_width() {
        let screens = vec![
            screen(-1000, 0, 0, 500, true),
            screen(0, -200, 500, 800, false),
        ];
        let geo = layout_geometry(
            &screens,
            Rect {
                left: 0,
                top: 0,
                right: 760,
                bottom: 700,
            },
            LayoutDirection::Portrait,
            360,
            80,
        )
        .unwrap();
        assert_eq!(geo.axis, LayoutAxis::Portrait);
        assert_eq!(geo.screen_rects[0].left, 20);
        assert_eq!(geo.screen_rects[0].right, 380);
        assert_eq!(geo.screen_rects[0].top, 100);
        assert_eq!(geo.screen_rects[0].bottom, 280);
        assert!((geo.scales[0] - 0.36).abs() < 1e-5);
        assert!((geo.scales[1] - 0.72).abs() < 1e-5);
        assert_eq!(
            canvas_to_screen_with_origin(&geo, 200.0, 640.0),
            Some((1, 250, 300))
        );
    }

    #[test]
    fn auto_picks_portrait_when_narrow_or_tall() {
        let screens = vec![screen(0, 0, 1920, 1080, true)];
        assert_eq!(
            layout_geometry(
                &screens,
                Rect {
                    left: 0,
                    top: 0,
                    right: 760,
                    bottom: 700
                },
                LayoutDirection::Auto,
                360,
                80
            )
            .unwrap()
            .axis,
            LayoutAxis::Portrait
        );
        assert_eq!(
            layout_geometry(
                &screens,
                Rect {
                    left: 0,
                    top: 0,
                    right: 1100,
                    bottom: 700
                },
                LayoutDirection::Auto,
                360,
                80
            )
            .unwrap()
            .axis,
            LayoutAxis::Horizontal
        );
    }

    #[test]
    fn query_matches_program_title_handle_and_screen() {
        let mut w = win(0xabc123, "Quarterly Planning", 1, 10, 20, 400, 300);
        w.program = "planner.exe".into();
        for q in [
            "planner",
            "QUARTERLY",
            "abc123",
            "0xabc",
            "屏幕 2",
            "screen 2",
        ] {
            assert!(window_matches_query(&w, q), "query {q} should match");
        }
        assert!(!window_matches_query(&w, "screen 1"));
        assert!(window_matches_query(&w, " "));
    }

    #[test]
    fn layout_orders_matches_last_and_dims_unmatched() {
        let windows = vec![
            win(1, "background", 0, 0, 0, 100, 80),
            win(2, "needle", 0, 0, 0, 100, 80),
        ];
        let ordered = layout_draw_order(&windows, "needle");
        assert_eq!(ordered.len(), 2);
        assert_eq!(ordered.last().unwrap().hwnd, 2);
        assert_eq!(layout_dim_alpha(ordered[0], "needle"), 72);
        assert_eq!(layout_dim_alpha(ordered[1], "needle"), 255);
    }

    #[test]
    fn layout_card_rect_offsets_by_real_screen_and_scales() {
        // Screen 2 sits to the right at x=1920; window inside it at (2000, 100).
        let screens = vec![
            screen(0, 0, 1920, 1080, true),
            screen(1920, 0, 3840, 1080, false),
        ];
        let geo = layout_geometry(
            &screens,
            Rect {
                left: 0,
                top: 0,
                right: 1080,
                bottom: 700,
            },
            LayoutDirection::Auto,
            0,
            40,
        )
        .unwrap();
        let w = win(0xabc, "Second screen window", 1, 2000, 100, 400, 300);
        let card = layout_card_rect(&w, &geo);
        // The window is 400px wide on a 1920px screen, so half the screen width.
        assert!(
            card.width() > card.height(),
            "card keeps window aspect ratio"
        );
        // The card must be inside screen 2's canvas rect (right half).
        let screen2 = geo.screen_rects[1];
        assert!(card.left >= screen2.left && card.left < screen2.right);
    }
}
