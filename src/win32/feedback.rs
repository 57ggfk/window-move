//! Brief, non-activating feedback that remains above the newly activated window.
use super::ffi::{
    CreateWindowExW, DeleteObject, DestroyWindow, GetSystemMetrics, SendMessageW, ShowWindow,
};
use crate::model::{Screen, HWND};
use std::time::Duration;

const TIMEOUT_MS: u32 = 800;
const WS_POPUP: u32 = 0x80000000;
const WS_EX_TOPMOST: u32 = 0x00000008;
const WS_EX_TRANSPARENT: u32 = 0x00000020;
const WS_EX_TOOLWINDOW: u32 = 0x00000080;
const WS_EX_LAYERED: u32 = 0x00080000;
const WS_EX_NOACTIVATE: u32 = 0x08000000;
const SS_CENTER: u32 = 1;
const SS_CENTERIMAGE: u32 = 0x200;
const SS_NOPREFIX: u32 = 0x80;
const SW_SHOWNOACTIVATE: i32 = 4;
const WM_SETFONT: u32 = 0x30;
const LWA_ALPHA: u32 = 2;
const WM_GETFONT: u32 = 0x31;

#[link(name = "gdi32")]
extern "system" {
    fn CreateFontW(
        height: i32,
        width: i32,
        escapement: i32,
        orientation: i32,
        weight: i32,
        italic: u32,
        underline: u32,
        strikeout: u32,
        charset: u32,
        output_precision: u32,
        clip_precision: u32,
        quality: u32,
        pitch: u32,
        face: *const u16,
    ) -> *mut std::ffi::c_void;
}

#[link(name = "user32")]
extern "system" {
    fn GetDoubleClickTime() -> u32;
    fn SetLayeredWindowAttributes(hwnd: HWND, key: u32, alpha: u8, flags: u32) -> i32;
    fn SetTimer(
        hwnd: HWND,
        id: usize,
        ms: u32,
        callback: unsafe extern "system" fn(HWND, u32, usize, u32),
    ) -> usize;
    fn KillTimer(hwnd: HWND, id: usize) -> i32;
}

pub(crate) fn double_click(elapsed: Duration, dx: f32, dy: f32) -> bool {
    const SM_CXDOUBLECLK: i32 = 36;
    const SM_CYDOUBLECLK: i32 = 37;
    unsafe {
        elapsed <= Duration::from_millis(GetDoubleClickTime().into())
            && dx.abs() * 2. <= GetSystemMetrics(SM_CXDOUBLECLK) as f32
            && dy.abs() * 2. <= GetSystemMetrics(SM_CYDOUBLECLK) as f32
    }
}

unsafe extern "system" fn dismiss(hwnd: HWND, _: u32, id: usize, _: u32) {
    KillTimer(hwnd, id);
    let font = SendMessageW(hwnd, WM_GETFONT, 0, 0);
    DestroyWindow(hwnd);
    if font != 0 {
        DeleteObject(font as *mut std::ffi::c_void);
    }
}

pub(crate) fn activation_hint(screen: &Screen, message: &str) -> Option<HWND> {
    let work = screen.work_rect.unwrap_or(screen.rect);
    let scaled = |dip: i32| dip * screen.dpi.max(96) as i32 / 96;
    let width = scaled(404).min(work.width());
    let height = scaled(38).min(work.height());
    let class: Vec<_> = "STATIC\0".encode_utf16().collect();
    // The same prefix as the manager keeps this popup out of enumeration.
    let title: Vec<_> = format!("Window Move · {message}\0")
        .encode_utf16()
        .collect();
    unsafe {
        let hwnd = CreateWindowExW(
            WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_LAYERED | WS_EX_TRANSPARENT,
            class.as_ptr(),
            title.as_ptr(),
            WS_POPUP | SS_CENTER | SS_CENTERIMAGE | SS_NOPREFIX,
            work.left + (work.width() - width) / 2,
            (work.bottom - height - scaled(48)).max(work.top),
            width,
            height,
            0,
            0,
            0,
            std::ptr::null_mut(),
        );
        if hwnd == 0 {
            return None;
        }
        if SetLayeredWindowAttributes(hwnd, 0, 248, LWA_ALPHA) == 0
            || SetTimer(hwnd, 1, TIMEOUT_MS, dismiss) == 0
        {
            DestroyWindow(hwnd);
            return None;
        }
        let family: Vec<_> = "Segoe UI\0".encode_utf16().collect();
        let font = CreateFontW(
            -scaled(15),
            0,
            0,
            0,
            500,
            0,
            0,
            0,
            1,
            0,
            0,
            5,
            0,
            family.as_ptr(),
        );
        if !font.is_null() {
            SendMessageW(hwnd, WM_SETFONT, font as usize, 0);
        }
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        Some(hwnd)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::win32::{
        capture::draw_client,
        enumerate_screens, enumerate_windows,
        ffi::{GetForegroundWindow, GetWindowLongPtrW, IsWindow, IsWindowVisible, GWL_EXSTYLE},
    };
    use windows::Win32::UI::WindowsAndMessaging::{DispatchMessageW, PeekMessageW, MSG, PM_REMOVE};
    #[test]
    #[ignore = "requires a private Windows desktop"]
    fn desktop_hint_is_temporary_and_never_takes_focus() {
        let screen = &enumerate_screens().unwrap()[0];
        let foreground = unsafe { GetForegroundWindow() };
        use crate::i18n::{tr, Language};
        for (language, key, name) in [
            (Language::ZhCn, "activated", "cn"),
            (Language::ZhTw, "activation_failed", "tw"),
            (Language::En, "target_stale", "en"),
        ] {
            let start = std::time::Instant::now();
            let hwnd = activation_hint(screen, tr(language, key)).unwrap();
            assert_ne!(unsafe { IsWindowVisible(hwnd) }, 0);
            assert_eq!(foreground, unsafe { GetForegroundWindow() });
            assert!(!enumerate_windows(0, std::slice::from_ref(screen))
                .iter()
                .any(|w| w.hwnd == hwnd));
            let flags = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) } as u32;
            let required = WS_EX_NOACTIVATE
                | WS_EX_TOPMOST
                | WS_EX_TRANSPARENT
                | WS_EX_LAYERED
                | WS_EX_TOOLWINDOW;
            assert_eq!(flags & required, required);
            if let Some(folder) = std::env::var_os("WM_UI_SHOTS") {
                let (w, h, pixels) = draw_client(hwnd).unwrap();
                assert!(
                    pixels.chunks_exact(4).any(|p| p != &pixels[..4]),
                    "empty feedback"
                );
                let path = std::path::PathBuf::from(folder);
                std::fs::create_dir_all(&path).unwrap();
                std::fs::write(path.join(format!("activation-{name}-{w}x{h}.rgba")), pixels)
                    .unwrap();
            }
            while unsafe { IsWindow(hwnd) } != 0 && start.elapsed() < Duration::from_secs(2) {
                let mut message = MSG::default();
                unsafe {
                    while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
                        DispatchMessageW(&message);
                    }
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            println!("Activation feedback was visible for {:?}", start.elapsed());
            assert!((500..=1000).contains(&start.elapsed().as_millis()));
            assert_eq!(unsafe { IsWindow(hwnd) }, 0);
            assert_eq!(foreground, unsafe { GetForegroundWindow() });
        }
    }
}
