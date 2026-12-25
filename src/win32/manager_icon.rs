use super::ffi::{GetModuleHandleW, GetProcAddress, GetSystemMetrics, LoadImageW, SendMessageW};
use crate::model::HWND;
use std::ffi::c_void;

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
}
