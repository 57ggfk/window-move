use super::*;
use crate::model::{WindowState, WindowTarget};
use crate::win32::ffi::{
    raw_to_rect, CreateWindowExW, DestroyWindow, DwmGetWindowAttribute, RawRect, SetWindowPos,
    ShowWindow,
};
use crate::win32::{enumerate_screens, enumerate_windows, window_placement};

#[link(name = "dwmapi")]
extern "system" {
    fn DwmSetWindowAttribute(hwnd: HWND, attr: u32, value: *const u32, size: u32) -> i32;
    fn DwmFlush() -> i32;
}

struct Fixture(HWND);

fn window_info(target: WindowTarget) -> WindowInfo {
    let placement = window_placement(target.hwnd).unwrap();
    WindowInfo {
        hwnd: target.hwnd,
        pid: target.pid,
        title: "Frame fixture".into(),
        program: String::new(),
        screen: 0,
        rect: placement.rect,
        state: placement.state,
        topmost: false,
    }
}

fn capture(target: WindowTarget, width: i32) -> Option<(u32, u32, Vec<u8>)> {
    capture_window(
        &window_info(target),
        &[],
        PrivacyMode::Normal,
        width,
        GLASS_BLUR_DEFAULT,
        || true,
    )
}

fn target(hwnd: HWND) -> WindowTarget {
    WindowTarget {
        hwnd,
        pid: std::process::id(),
    }
}

impl Fixture {
    fn new(style: u32, owner: HWND) -> Self {
        let class: Vec<_> = "STATIC\0".encode_utf16().collect();
        let title: Vec<_> = "Frame fixture\0".encode_utf16().collect();
        let hwnd = unsafe {
            CreateWindowExW(
                0,
                class.as_ptr(),
                title.as_ptr(),
                style | 0x10000000,
                64,
                64,
                640,
                420,
                owner,
                0,
                0,
                std::ptr::null_mut(),
            )
        };
        assert_eq!(window_pid(hwnd), Some(std::process::id()));
        Self(hwnd)
    }

    fn set(&self, attr: u32, value: u32) -> i32 {
        unsafe { DwmSetWindowAttribute(self.0, attr, &value, 4) }
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        unsafe { DestroyWindow(self.0) };
    }
}

#[test]
#[ignore = "requires a private Windows 11 desktop with DWM"]
fn desktop_preview_visible_bounds() {
    let _dpi = frame::PhysicalPixels::enter().unwrap();
    let fixture = Fixture::new(0x00cf0000, 0);
    let hwnd = fixture.0;
    const DWMWA_SYSTEMBACKDROP_TYPE: u32 = 38;
    const DWMSBT_MAINWINDOW: u32 = 2;
    println!(
        "screens={:?}, backdrop={}",
        enumerate_screens(),
        fixture.set(DWMWA_SYSTEMBACKDROP_TYPE, DWMSBT_MAINWINDOW)
    );
    let mut errors = Vec::new();
    for i in 0..16 {
        unsafe {
            match i {
                0 => (),
                1 => {
                    ShowWindow(hwnd, 3);
                }
                2 | 4 => {
                    ShowWindow(hwnd, 9);
                }
                3 => {
                    ShowWindow(hwnd, 6);
                    assert!(capture(target(hwnd), 1920).is_none());
                    let screens = enumerate_screens().unwrap();
                    assert!(enumerate_windows(0, &screens)
                        .iter()
                        .any(|w| w.target() == target(hwnd) && w.state == WindowState::Minimized));
                    continue;
                }
                _ => {
                    assert_ne!(
                        SetWindowPos(hwnd, 0, 64, 64, 640 + i * 9, 420 + i * 7, 0x14),
                        0
                    );
                }
            }
            DwmFlush();
        }
        let rect = window_placement(hwnd).unwrap().rect;
        let mut frame: RawRect = unsafe { mem::zeroed() };
        let status =
            unsafe { DwmGetWindowAttribute(hwnd, 9, (&mut frame as *mut RawRect).cast(), 16) };
        let frame = raw_to_rect(frame);
        let (width, height, pixels) = capture(target(hwnd), 8192).unwrap();
        let at = |x, y| {
            let start = ((y * width + x) * 4) as usize;
            &pixels[start..start + 4]
        };
        println!("step={i} outer={rect:?} DWM({status})={frame:?} captured={width}x{height} left={:?} center={:?} bottom={:?}",
            at(0,height/2), at(width/2,height/2), at(width/2,height-1));
        assert_eq!(status, 0);
        if (width as i32, height as i32) != (frame.width(), frame.height()) {
            errors.push(i);
        }
    }
    assert!(errors.is_empty(), "wrong source bounds {errors:?}");
}

#[test]
#[ignore = "requires a private Windows desktop with DWM"]
fn desktop_preview_rejects_resize_during_print() {
    let fixture = Fixture::new(0x00cf0000, 0);
    let win = window_info(target(fixture.0));
    PRINTS.set(0);
    let result = capture_window(
        &win,
        &[],
        PrivacyMode::Normal,
        320,
        GLASS_BLUR_DEFAULT,
        || {
            // The collector rechecks cancellation immediately after PrintWindow.
            if PRINTS.get() == 1 {
                assert_ne!(
                    unsafe { SetWindowPos(fixture.0, 0, 64, 64, 525, 450, 0x14) },
                    0
                );
            }
            true
        },
    );
    assert_eq!(PRINTS.get(), 1);
    assert!(result.is_none());
    assert!(capture(win.target(), 320).is_some());
}

#[test]
#[ignore = "requires a private Windows desktop with DWM"]
fn desktop_preview_cloaked_surface_and_independent_windows() {
    let screens = enumerate_screens().unwrap();
    let first = Fixture::new(0x00cf0000, 0);
    let second = Fixture::new(0x00cf0000, 0);
    let popup = Fixture::new(0x80000000, first.0);
    let helper = Fixture::new(0x80000000, first.0);
    let members = || {
        let mut ids = enumerate_windows(0, &screens)
            .into_iter()
            .filter(|w| w.pid == std::process::id())
            .map(|w| w.hwnd)
            .collect::<Vec<_>>();
        ids.sort();
        ids
    };
    assert_eq!(members().len(), 4);
    const DWMWA_CLOAK: u32 = 13;
    assert_eq!(helper.set(DWMWA_CLOAK, 1), 0);
    unsafe {
        DwmFlush();
    }
    let mut cloak = 0u32;
    assert_eq!(
        unsafe { DwmGetWindowAttribute(helper.0, 14, (&mut cloak as *mut u32).cast(), 4) },
        0
    );
    let mut expected = [first.0, second.0, popup.0];
    expected.sort();
    println!("cloak={cloak} count={}", members().len());
    assert_ne!(cloak, 0);
    assert_eq!(members(), expected);
    assert!(capture(target(helper.0), 320).is_none());
    for _ in 0..12 {
        let transient = Fixture::new(0x80000000, first.0);
        assert!(members().contains(&transient.0));
        drop(transient);
        assert_eq!(members(), expected);
    }
    assert_eq!(helper.set(DWMWA_CLOAK, 0), 0);
    assert_eq!(members().len(), 4);
}

#[test]
#[ignore = "requires a private Windows desktop"]
fn desktop_preview_black_window_is_content() {
    let _dpi = frame::PhysicalPixels::enter().unwrap();
    let window = Fixture::new(0x80000004, 0); // WS_POPUP | SS_BLACKRECT
    assert!(capture(
        WindowTarget {
            hwnd: window.0,
            pid: 0
        },
        320
    )
    .is_none());
    let (width, height, bytes) = capture(target(window.0), 320).unwrap();
    assert_eq!((width, height), (320, 210));
    assert!(bytes.chunks_exact(4).all(|p| p[..3] == [0; 3]));
}

#[test]
#[ignore = "requires a private Windows desktop with DWM"]
fn desktop_preview_scales_a_legacy_window_in_its_own_dpi_context() {
    // The Rust test binary is DPI unaware. Create the fixture before switching
    // the capture thread to physical coordinates, as a per-monitor GUI would.
    let fixture = Fixture::new(0x00cf0000, 0);
    let hwnd = fixture.0;
    let logical = window_placement(hwnd).unwrap().rect;
    let _dpi = frame::PhysicalPixels::enter().unwrap();
    unsafe { DwmFlush() };
    let physical = window_placement(hwnd).unwrap().rect;
    let mut visible: RawRect = unsafe { mem::zeroed() };
    assert_eq!(
        unsafe { DwmGetWindowAttribute(hwnd, 9, (&mut visible as *mut RawRect).cast(), 16) },
        0
    );
    let visible = raw_to_rect(visible);
    let (w, h, _) = capture(target(hwnd), 8192).unwrap();
    println!("logical={logical:?} physical={physical:?} visible={visible:?} captured={w}x{h}");
    let project = |offset: i32, native: i32, physical: i32| {
        (offset as f64 * native as f64 / physical as f64).round() as u32
    };
    let x = |edge| project(edge - physical.left, logical.width(), physical.width());
    let y = |edge| project(edge - physical.top, logical.height(), physical.height());
    assert_eq!(w, x(visible.right) - x(visible.left));
    assert_eq!(h, y(visible.bottom) - y(visible.top));
}

#[test]
#[ignore = "requires a private Windows desktop"]
fn desktop_window_icon_caps_synthetic_sources_and_keeps_transparency() {
    const WM_SETICON: u32 = 0x0080;
    let fixture = Fixture::new(0x80000000, 0);
    for source in [16usize, 32] {
        let (icon, path) = super::tests::load_icon_fixture(source);
        unsafe {
            super::super::ffi::SendMessageW(fixture.0, WM_SETICON, 1, icon as isize);
            super::super::ffi::SendMessageW(fixture.0, WM_SETICON, 0, icon as isize);
        }
        for requested in [16i32, 32, 64, 128] {
            let rendered = window_icon(fixture.0, requested)
                .unwrap_or_else(|| panic!("missing {requested}px icon from {source}px source"));
            let side = requested.min(source as i32) as u32;
            assert_eq!((rendered.width, rendered.height), (side, side));
            assert_eq!(rendered.pixels.len(), (side * side * 4) as usize);
            for (x, y) in [(0, 0), (side - 1, 0), (0, side - 1), (side - 1, side - 1)] {
                let offset = ((y * side + x) * 4) as usize;
                assert_eq!(
                    rendered.pixels[offset + 3],
                    0,
                    "{source}->{requested}: corner became opaque"
                );
            }
            let center = (((side / 2) * side + side / 2) * 4) as usize;
            assert_eq!(rendered.pixels[center + 3], 255);
        }
        unsafe {
            super::super::ffi::DestroyIcon(icon);
        }
        let _ = std::fs::remove_file(path);
    }
}
