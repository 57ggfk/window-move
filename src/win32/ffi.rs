use crate::model::{Rect, HWND};
use std::ffi::c_void;

pub(super) type HMONITOR = *mut c_void;
pub(super) type HDC = *mut c_void;

#[link(name = "dwmapi")]
extern "system" {
    pub(super) fn DwmGetWindowAttribute(
        hwnd: HWND,
        attribute: u32,
        value: *mut c_void,
        size: u32,
    ) -> i32;
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct RawRect {
    pub(super) left: i32,
    pub(super) top: i32,
    pub(super) right: i32,
    pub(super) bottom: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct RawPoint {
    pub(super) x: i32,
    pub(super) y: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct NativePlacement {
    pub(super) length: u32,
    pub(super) flags: u32,
    pub(super) show_cmd: u32,
    pub(super) min_position: RawPoint,
    pub(super) max_position: RawPoint,
    pub(super) normal_position: RawRect,
}

#[repr(C)]
pub(super) struct MonitorInfo {
    pub(super) cb_size: u32,
    pub(super) monitor_rect: RawRect,
    pub(super) work_rect: RawRect,
    pub(super) flags: u32,
}

#[repr(C)]
pub(super) struct IconInfo {
    pub(super) icon: i32,
    pub(super) x_hotspot: u32,
    pub(super) y_hotspot: u32,
    pub(super) mask: usize,
    pub(super) color: usize,
}

#[repr(C)]
pub(super) struct Bitmap {
    pub(super) kind: i32,
    pub(super) width: i32,
    pub(super) height: i32,
    pub(super) width_bytes: i32,
    pub(super) planes: u16,
    pub(super) bits_pixel: u16,
    pub(super) bits: *mut c_void,
}

#[repr(C)]
pub(super) struct WndClassW {
    pub(super) style: u32,
    pub(super) wnd_proc: Option<unsafe extern "system" fn(HWND, u32, usize, isize) -> isize>,
    pub(super) cls_extra: i32,
    pub(super) wnd_extra: i32,
    pub(super) instance: usize,
    pub(super) icon: usize,
    pub(super) cursor: usize,
    pub(super) background: usize,
    pub(super) menu_name: *const u16,
    pub(super) class_name: *const u16,
    pub(super) small_icon: usize,
}

#[link(name = "user32")]
extern "system" {
    pub(super) fn GetCursorPos(point: *mut RawPoint) -> i32;
    pub(super) fn GetWindowPlacement(hwnd: HWND, placement: *mut NativePlacement) -> i32;
    pub(super) fn SetWindowPlacement(hwnd: HWND, placement: *const NativePlacement) -> i32;
    pub(super) fn EnumDisplayMonitors(
        dc: HDC,
        clip: *const RawRect,
        callback: Option<unsafe extern "system" fn(HMONITOR, HDC, *mut RawRect, isize) -> i32>,
        data: isize,
    ) -> i32;
    pub(super) fn GetMonitorInfoW(monitor: HMONITOR, info: *mut MonitorInfo) -> i32;
    pub(super) fn EnumWindows(
        callback: Option<unsafe extern "system" fn(HWND, isize) -> i32>,
        data: isize,
    ) -> i32;
    pub(super) fn GetTopWindow(parent: HWND) -> HWND;
    pub(super) fn GetWindow(hwnd: HWND, command: u32) -> HWND;
    pub(super) fn IsWindowVisible(hwnd: HWND) -> i32;
    pub(super) fn GetWindowTextLengthW(hwnd: HWND) -> i32;
    pub(super) fn GetWindowTextW(hwnd: HWND, text: *mut u16, max: i32) -> i32;
    pub(super) fn GetWindowRect(hwnd: HWND, rect: *mut RawRect) -> i32;
    pub(super) fn MonitorFromWindow(hwnd: HWND, flags: u32) -> HMONITOR;
    pub(super) fn MonitorFromRect(rect: *const RawRect, flags: u32) -> HMONITOR;
    pub(super) fn GetWindowThreadProcessId(hwnd: HWND, pid: *mut u32) -> u32;
    pub(super) fn IsIconic(hwnd: HWND) -> i32;
    pub(super) fn IsZoomed(hwnd: HWND) -> i32;
    pub(super) fn IsWindow(hwnd: HWND) -> i32;
    pub(super) fn SetWindowPos(
        hwnd: HWND,
        after: HWND,
        x: i32,
        y: i32,
        cx: i32,
        cy: i32,
        flags: u32,
    ) -> i32;
    pub(super) fn ShowWindow(hwnd: HWND, command: i32) -> i32;
    pub(super) fn PostMessageW(hwnd: HWND, message: u32, wparam: usize, lparam: isize) -> i32;
    pub(super) fn RegisterClassW(class: *const WndClassW) -> i16;
    pub(super) fn CreateWindowExW(
        ex_style: u32,
        class_name: *const u16,
        window_name: *const u16,
        style: u32,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        parent: HWND,
        menu: usize,
        instance: usize,
        param: *mut c_void,
    ) -> HWND;
    pub(super) fn FindWindowExW(
        parent: HWND,
        after: HWND,
        class_name: *const u16,
        window_name: *const u16,
    ) -> HWND;
    pub(super) fn DestroyWindow(hwnd: HWND) -> i32;
    pub(super) fn DefWindowProcW(hwnd: HWND, message: u32, wparam: usize, lparam: isize) -> isize;
    pub(super) fn SetWindowSubclass(
        hwnd: usize,
        callback: Option<
            unsafe extern "system" fn(usize, u32, usize, isize, usize, usize) -> isize,
        >,
        id: usize,
        reference: usize,
    ) -> i32;
    pub(super) fn DefSubclassProc(hwnd: usize, message: u32, wparam: usize, lparam: isize)
        -> isize;
    pub(super) fn RegisterHotKey(hwnd: HWND, id: i32, modifiers: u32, vk: u32) -> i32;
    pub(super) fn UnregisterHotKey(hwnd: HWND, id: i32) -> i32;
    pub(super) fn GetWindowLongPtrW(hwnd: HWND, index: i32) -> isize;
    pub(super) fn SetForegroundWindow(hwnd: HWND) -> i32;
    pub(super) fn GetForegroundWindow() -> HWND;
    pub(super) fn GetActiveWindow() -> HWND;
    pub(super) fn GetFocus() -> HWND;
    pub(super) fn PrintWindow(hwnd: HWND, hdc: *mut c_void, flags: u32) -> i32;
    pub(super) fn GetSystemMetrics(index: i32) -> i32;
    pub(super) fn LoadImageW(
        instance: usize,
        name: *const u16,
        kind: u32,
        width: i32,
        height: i32,
        flags: u32,
    ) -> usize;
    pub(super) fn SendMessageW(hwnd: HWND, message: u32, wparam: usize, lparam: isize) -> isize;
    pub(super) fn SetLastError(error: u32) -> i32;
    pub(super) fn SendMessageTimeoutW(
        hwnd: HWND,
        message: u32,
        wparam: usize,
        lparam: isize,
        flags: u32,
        timeout: u32,
        result: *mut usize,
    ) -> isize;
    #[cfg_attr(target_pointer_width = "32", link_name = "GetClassLongW")]
    pub(super) fn GetClassLongPtrW(hwnd: HWND, index: i32) -> usize;
    pub(super) fn DrawIconEx(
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
    pub(super) fn GetIconInfo(icon: usize, info: *mut IconInfo) -> i32;
    pub(super) fn DestroyIcon(icon: usize) -> i32;
}

#[link(name = "shell32")]
extern "system" {
    pub(super) fn ExtractIconExW(
        path: *const u16,
        index: i32,
        large: *mut usize,
        small: *mut usize,
        count: u32,
    ) -> u32;
}

#[link(name = "gdi32")]
extern "system" {
    pub(super) fn CreateCompatibleDC(dc: HDC) -> HDC;
    pub(super) fn CreateDIBSection(
        dc: HDC,
        info: *const BitmapInfoHeader,
        usage: u32,
        bits: *mut *mut u8,
        section: *mut c_void,
        offset: u32,
    ) -> *mut c_void;
    pub(super) fn SelectObject(dc: HDC, object: *mut c_void) -> *mut c_void;
    pub(super) fn DeleteObject(object: *mut c_void) -> i32;
    pub(super) fn GetObjectW(object: *mut c_void, size: i32, buffer: *mut c_void) -> i32;
    pub(super) fn DeleteDC(dc: HDC) -> i32;
    pub(super) fn GetStockObject(index: i32) -> *mut c_void;
    pub(super) fn GdiFlush() -> i32;
    pub(super) fn SetStretchBltMode(dc: HDC, mode: i32) -> i32;
    pub(super) fn SetBrushOrgEx(dc: HDC, left: i32, top: i32, previous: *mut c_void) -> i32;
    pub(super) fn StretchBlt(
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

#[link(name = "advapi32")]
extern "system" {
    pub(super) fn RegOpenKeyExW(
        key: *mut c_void,
        sub_key: *const u16,
        options: u32,
        access: u32,
        result: *mut *mut c_void,
    ) -> i32;
    pub(super) fn RegQueryValueExW(
        key: *mut c_void,
        value_name: *const u16,
        reserved: *mut u32,
        kind: *mut u32,
        data: *mut u8,
        size: *mut u32,
    ) -> i32;
    pub(super) fn RegCloseKey(key: *mut c_void) -> i32;
    pub(super) fn RegSetKeyValueW(
        key: *mut c_void,
        sub_key: *const u16,
        value_name: *const u16,
        kind: u32,
        data: *const c_void,
        size: u32,
    ) -> i32;
    pub(super) fn RegDeleteKeyValueW(
        key: *mut c_void,
        sub_key: *const u16,
        value_name: *const u16,
    ) -> i32;
}

#[link(name = "wininet")]
extern "system" {
    pub(super) fn InternetOpenW(
        agent: *const u16,
        access: u32,
        proxy: *const u16,
        bypass: *const u16,
        flags: u32,
    ) -> *mut c_void;
    pub(super) fn InternetSetOptionW(
        handle: *mut c_void,
        option: u32,
        buffer: *mut c_void,
        length: u32,
    ) -> i32;
    pub(super) fn InternetOpenUrlW(
        session: *mut c_void,
        url: *const u16,
        headers: *const u16,
        headers_length: u32,
        flags: u32,
        context: usize,
    ) -> *mut c_void;
    pub(super) fn HttpQueryInfoW(
        request: *const c_void,
        level: u32,
        buffer: *mut c_void,
        length: *mut u32,
        index: *mut u32,
    ) -> i32;
    pub(super) fn InternetReadFile(
        request: *const c_void,
        buffer: *mut u8,
        to_read: u32,
        read: *mut u32,
    ) -> i32;
    pub(super) fn InternetCloseHandle(handle: *mut c_void) -> i32;
}

#[repr(C)]
pub(super) struct BitmapInfoHeader {
    pub(super) size: u32,
    pub(super) width: i32,
    pub(super) height: i32,
    pub(super) planes: u16,
    pub(super) bit_count: u16,
    pub(super) compression: u32,
    pub(super) size_image: u32,
    pub(super) x_pels_per_meter: i32,
    pub(super) y_pels_per_meter: i32,
    pub(super) clr_used: u32,
    pub(super) clr_important: u32,
}

#[link(name = "kernel32")]
extern "system" {
    pub(super) fn AttachConsole(process_id: u32) -> i32;
    pub(super) fn GetUserDefaultUILanguage() -> u16;
    pub(super) fn GetModuleHandleW(name: *const u16) -> usize;
    pub(super) fn CreateMutexW(
        attributes: *const c_void,
        initial_owner: i32,
        name: *const u16,
    ) -> *mut c_void;
    pub(super) fn GetProcAddress(module: usize, name: *const std::ffi::c_char) -> *const c_void;
    pub(super) fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut c_void;
    pub(super) fn CloseHandle(handle: *mut c_void) -> i32;
    pub(super) fn QueryFullProcessImageNameW(
        process: *mut c_void,
        flags: u32,
        name: *mut u16,
        size: *mut u32,
    ) -> i32;
}

#[link(name = "shcore")]
extern "system" {
    pub(super) fn GetDpiForMonitor(monitor: HMONITOR, kind: i32, x: *mut u32, y: *mut u32) -> i32;
}

pub(super) const GWL_EXSTYLE: i32 = -20;
pub(super) const WS_EX_TOPMOST: isize = 0x00000008;
pub(super) const ERROR_ALREADY_EXISTS: u32 = 183;
pub(super) const ERROR_HOTKEY_ALREADY_EXISTS: u32 = 1418;
pub(super) const HWND_MESSAGE: HWND = -3isize as HWND;
pub(super) const WM_HOTKEY: u32 = 0x0312;

pub(super) fn raw_to_rect(r: RawRect) -> Rect {
    Rect {
        left: r.left,
        top: r.top,
        right: r.right,
        bottom: r.bottom,
    }
}
