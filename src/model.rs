#![forbid(unsafe_code)]

pub const LIST_PREVIEW_WIDTH: i32 = 320;

/// A raw window handle stored as a usize for easy `Clone`/`Send`/comparison.
pub type HWND = usize;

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

    pub fn valid_restore_bounds(&self) -> bool {
        (self.left, self.top) != (-32000, -32000)
            && self.right.saturating_sub(self.left) > 1
            && self.bottom.saturating_sub(self.top) > 1
    }
    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }
    pub fn intersects(&self, other: &Rect) -> bool {
        self.left < other.right
            && other.left < self.right
            && self.top < other.bottom
            && other.top < self.bottom
    }
}

pub fn is_offscreen(rect: &Rect, screens: &[Screen]) -> bool {
    !screens.iter().any(|screen| rect.intersects(&screen.rect))
}

#[cfg(test)]
mod offscreen_tests {
    use super::*;

    fn screen(left: i32, top: i32, right: i32, bottom: i32) -> Screen {
        Screen {
            monitor: 1,
            rect: Rect {
                left,
                top,
                right,
                bottom,
            },
            primary: true,
            work_rect: None,
            dpi: 96,
        }
    }

    #[test]
    fn detects_offscreen_and_overlapping_windows() {
        let screens = [screen(0, 0, 1920, 1080), screen(1920, 0, 3840, 1080)];
        assert!(is_offscreen(
            &Rect {
                left: 5000,
                top: 100,
                right: 5600,
                bottom: 600,
            },
            &screens
        ));
        assert!(is_offscreen(
            &Rect {
                left: -800,
                top: 100,
                right: -100,
                bottom: 600,
            },
            &screens
        ));
        assert!(!is_offscreen(
            &Rect {
                left: -100,
                top: 100,
                right: 200,
                bottom: 600,
            },
            &screens
        ));
        assert!(!is_offscreen(
            &Rect {
                left: 1910,
                top: 100,
                right: 2000,
                bottom: 600,
            },
            &screens
        ));
        assert!(is_offscreen(
            &Rect {
                left: 0,
                top: 0,
                right: 100,
                bottom: 100,
            },
            &[]
        ));
    }
}

/// A physical display (monitor). 屏幕 = physical display, never a virtual desktop.
#[derive(Clone, Debug, PartialEq)]
pub struct Screen {
    pub monitor: usize,
    pub rect: Rect,
    /// Desktop area excluding taskbars and docked app bars.
    pub work_rect: Option<Rect>,
    pub primary: bool,
    pub dpi: u32,
}

impl Screen {
    pub fn target(&self) -> ScreenTarget {
        ScreenTarget {
            monitor: self.monitor,
            rect: self.rect,
            dpi: self.dpi,
        }
    }

    /// Resolution in physical pixels.
    pub fn resolution(&self) -> (i32, i32) {
        (self.rect.width(), self.rect.height())
    }
    /// Scale factor relative to 96 DPI, rounded to a common percentage.
    pub fn scale_percent(&self) -> u32 {
        ((self.dpi as u64 * 100 / 96) as u32).max(100)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScreenTarget {
    pub monitor: usize,
    rect: Rect,
    dpi: u32,
}

impl ScreenTarget {
    pub fn index_in(self, screens: &[Screen]) -> Option<usize> {
        screens.iter().position(|screen| screen.target() == self)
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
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
            .or_else(|| {
                if !self.rect.valid_restore_bounds() {
                    return None;
                }
                screens
                    .iter()
                    .enumerate()
                    .filter(|(_, screen)| self.rect.intersects(&screen.rect))
                    .max_by_key(|(_, screen)| {
                        let width = screen.rect.right.min(self.rect.right)
                            - screen.rect.left.max(self.rect.left);
                        let height = screen.rect.bottom.min(self.rect.bottom)
                            - screen.rect.top.max(self.rect.top);
                        i64::from(width) * i64::from(height)
                    })
                    .map(|(i, _)| i)
            })
            .or_else(|| screens.iter().position(|screen| screen.primary))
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
