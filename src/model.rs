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
