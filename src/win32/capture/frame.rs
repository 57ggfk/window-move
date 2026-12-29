use crate::model::{Rect, HWND};
use crate::win32::ffi::{
    raw_to_rect, DwmGetWindowAttribute, GetModuleHandleW, GetProcAddress, GetWindowRect, IsIconic,
    RawRect,
};
use crate::win32::windows::is_cloaked;
use std::ffi::c_void;
use std::mem;

type SetThreadDpi = unsafe extern "system" fn(isize) -> isize;

// GetWindowRect is virtualized, but DWM always returns physical pixels.
// Scope the override to the calling capture thread, including PrintWindow.
pub(super) struct PhysicalPixels {
    set: SetThreadDpi,
    previous: isize,
}

impl PhysicalPixels {
    pub(super) fn enter() -> Option<Self> {
        const PER_MONITOR_AWARE: isize = -3;
        // The API is optional on Windows 10 before 1607.
        unsafe {
            let module = GetModuleHandleW(windows::core::w!("user32.dll").as_ptr());
            if module == 0 {
                return None;
            }
            let address = GetProcAddress(module, c"SetThreadDpiAwarenessContext".as_ptr());
            let set = mem::transmute::<*const c_void, Option<SetThreadDpi>>(address)?;
            let previous = set(PER_MONITOR_AWARE);
            (previous != 0).then(|| Self { set, previous })
        }
    }
}

impl Drop for PhysicalPixels {
    fn drop(&mut self) {
        unsafe { (self.set)(self.previous) };
    }
}

fn visible_frame(hwnd: HWND) -> Option<Rect> {
    const DWMWA_EXTENDED_FRAME_BOUNDS: u32 = 9;
    let mut frame: RawRect = unsafe { mem::zeroed() };
    let status = unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            (&mut frame as *mut RawRect).cast(),
            size_of::<RawRect>() as u32,
        )
    };
    (status >= 0).then(|| raw_to_rect(frame))
}

fn source_rect(outer: Rect, visible: Option<Rect>) -> Rect {
    let frame = visible
        .filter(|r| {
            r.left >= outer.left
                && r.top >= outer.top
                && r.right <= outer.right
                && r.bottom <= outer.bottom
                && r.right > r.left
                && r.bottom > r.top
        })
        .unwrap_or(outer);
    Rect {
        left: frame.left - outer.left,
        top: frame.top - outer.top,
        right: frame.right - outer.left,
        bottom: frame.bottom - outer.top,
    }
}

#[derive(PartialEq)]
pub(super) struct Frame {
    pub outer: Rect,
    pub source: Rect,
}

impl Frame {
    pub(super) fn read(hwnd: HWND, physical: Option<&PhysicalPixels>) -> Option<Self> {
        let mut rect: RawRect = unsafe { mem::zeroed() };
        if is_cloaked(hwnd) || unsafe { IsIconic(hwnd) != 0 || GetWindowRect(hwnd, &mut rect) == 0 }
        {
            return None;
        }
        let outer = raw_to_rect(rect);
        let visible = physical.and_then(|_| visible_frame(hwnd));
        Some(Self {
            outer,
            source: source_rect(outer, visible),
        })
    }
}

#[test]
fn negative_origins_and_inconsistent_frames() {
    let outer = Rect {
        left: -1010,
        top: -80,
        right: 190,
        bottom: 720,
    };
    let visible = Rect {
        left: -999,
        top: -80,
        right: 178,
        bottom: 709,
    };
    assert_eq!(
        source_rect(outer, Some(visible)),
        Rect {
            left: 11,
            top: 0,
            right: 1188,
            bottom: 789
        }
    );
    let full = Rect {
        right: 1200,
        bottom: 800,
        ..Rect::default()
    };
    for frame in [
        None,
        Some(outer),
        Some(Rect::default()),
        Some(Rect {
            right: 191,
            ..visible
        }),
        Some(Rect {
            top: 800,
            ..visible
        }),
    ] {
        assert_eq!(source_rect(outer, frame), full);
    }
}
