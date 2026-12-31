//! Let Chromium repaint a covered surface before a preview is requested.

use super::windows::{window_pid, window_placement};
use crate::model::{WindowInfo, WindowState};
use windows::core::BOOL;
use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::UI::Accessibility::NotifyWinEvent;
use windows::Win32::UI::WindowsAndMessaging::{
    EnumChildWindows, GetClassNameW, GetWindowLongPtrW, IsWindowVisible, SetWindowLongPtrW,
    CHILDID_SELF, EVENT_OBJECT_STATECHANGE, GWL_EXSTYLE, OBJID_WINDOW, WS_EX_LAYERED,
    WS_EX_TRANSPARENT,
};

fn chromium_surface(hwnd: HWND) -> bool {
    let mut class = [0; 64];
    let len = unsafe { GetClassNameW(hwnd, &mut class) };
    let name = &class[..len as usize];
    // Both class names are static, NUL-terminated UTF-16 literals.
    unsafe {
        name.starts_with(windows::core::w!("Chrome_WidgetWin_").as_wide())
            || name == windows::core::w!("Chrome_RenderWidgetHostHWND").as_wide()
    }
}

// WebView hosts may expose only a descendant Chromium HWND.
unsafe extern "system" fn find_surface(hwnd: HWND, data: LPARAM) -> BOOL {
    if chromium_surface(hwnd) && IsWindowVisible(hwnd).as_bool() {
        *(data.0 as *mut bool) = true;
        return BOOL(0);
    }
    BOOL(1)
}

pub(crate) fn overlaps_chromium(manager: usize, win: &WindowInfo) -> bool {
    if manager == 0 || win.hwnd == 0 || manager == win.hwnd {
        return false;
    }
    let Some(placement) = window_placement(manager) else {
        return false;
    };
    if placement.state == WindowState::Minimized || !placement.rect.intersects(&win.rect) {
        return false;
    }
    let target = HWND(win.hwnd as _);
    if chromium_surface(target) {
        return true;
    }
    let mut found = false;
    unsafe {
        // EnumChildWindows invokes the callback synchronously on this thread.
        let _ = EnumChildWindows(
            Some(target),
            Some(find_surface),
            LPARAM(std::ptr::addr_of_mut!(found) as isize),
        );
    }
    found
}

// Chromium excludes WS_EX_TRANSPARENT windows from its opaque region.
// On a non-layered manager this changes paint ordering, not hit testing.
// Never apply it to a layered window, where input would pass through.
pub(crate) struct PreviewOcclusion(usize);

impl PreviewOcclusion {
    pub(crate) fn begin(manager: usize) -> Option<Self> {
        set_paint_order(manager, true).then(|| Self(manager))
    }
}

impl Drop for PreviewOcclusion {
    fn drop(&mut self) {
        set_paint_order(self.0, false);
    }
}

fn set_paint_order(manager: usize, begin: bool) -> bool {
    if window_pid(manager) != Some(std::process::id()) {
        return false;
    }
    let hwnd = HWND(manager as _);
    let flag = WS_EX_TRANSPARENT.0 as isize;
    unsafe {
        let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        if begin && style & (WS_EX_LAYERED.0 | WS_EX_TRANSPARENT.0) as isize != 0 {
            return false;
        }
        // winit may have changed topmost or other bits since we began.
        let next = if begin { style | flag } else { style & !flag };
        if next == style {
            return false;
        }
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, next);
        if GetWindowLongPtrW(hwnd, GWL_EXSTYLE) & flag != next & flag {
            return false;
        }
        NotifyWinEvent(
            EVENT_OBJECT_STATECHANGE,
            hwnd,
            OBJID_WINDOW.0,
            CHILDID_SELF as i32,
        );
    }
    true
}

// A disposable child surface with Chromium's window class. The parent owns it.
#[cfg(test)]
pub(crate) fn add_chromium_fixture(parent: usize) {
    use crate::win32::ffi::{
        CreateWindowExW, DefWindowProcW, GetModuleHandleW, RegisterClassW, WndClassW,
    };
    let name = windows::core::w!("Chrome_WidgetWin_0");
    unsafe {
        let instance = GetModuleHandleW(std::ptr::null());
        let class = WndClassW {
            instance,
            wnd_proc: Some(DefWindowProcW),
            class_name: name.as_ptr(),
            ..std::mem::zeroed()
        };
        RegisterClassW(&class);
        let child = CreateWindowExW(
            0,
            name.as_ptr(),
            name.as_ptr(),
            0x50000000,
            0,
            0,
            100,
            100,
            parent,
            0,
            instance,
            std::ptr::null_mut(),
        );
        assert_ne!(child, 0);
    }
}
