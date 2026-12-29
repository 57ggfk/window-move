use super::ffi::{GetWindowPlacement, NativePlacement, SetWindowPlacement};
use super::{is_current, window_placement};
use crate::i18n::errors;
use crate::model::{Screen, ScreenTarget, WindowPlacement, WindowState, WindowTarget};
use std::io;
use std::mem;

const SW_SHOWNOACTIVATE: u32 = 4;
const SW_SHOWMINNOACTIVE: u32 = 7;
const SW_SHOWMAXIMIZED: u32 = 3;

#[derive(Clone, Copy, Debug)]
pub(crate) struct WindowPosition {
    pub(crate) target: WindowTarget,
    screen: ScreenTarget,
    placement: WindowPlacement,
    native: NativePlacement,
}

impl WindowPosition {
    pub(crate) fn placement(self) -> WindowPlacement {
        self.placement
    }

    pub(crate) fn screen(self) -> ScreenTarget {
        self.screen
    }

    pub(crate) fn changed(self, position: WindowPlacement) -> bool {
        self.placement.rect != position.rect
            || self.placement.monitor != position.monitor
            || self.placement.state != position.state
    }
}

pub(crate) fn capture_position(
    target: WindowTarget,
    screens: &[Screen],
) -> io::Result<WindowPosition> {
    if !is_current(target) {
        return Err(io::Error::other(errors::STALE));
    }
    let placement =
        window_placement(target.hwnd).ok_or_else(|| io::Error::other(errors::READ_POSITION))?;
    let screen = screens
        .iter()
        .find(|screen| screen.monitor == placement.monitor)
        .ok_or_else(|| io::Error::other(errors::SCREEN_LOST))?
        .target();
    let mut native: NativePlacement = unsafe { mem::zeroed() };
    native.length = mem::size_of::<NativePlacement>() as u32;
    if unsafe { GetWindowPlacement(target.hwnd, &mut native) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(WindowPosition {
        target,
        screen,
        placement,
        native,
    })
}

pub(crate) fn restore_position(
    position: WindowPosition,
    screens: &[Screen],
) -> io::Result<WindowPlacement> {
    if position.screen.index_in(screens).is_none() {
        return Err(io::Error::other(errors::SCREEN_LOST));
    }
    if !is_current(position.target) {
        return Err(io::Error::other(errors::STALE));
    }
    let mut native = position.native;
    native.show_cmd = match position.placement.state {
        WindowState::Normal => SW_SHOWNOACTIVATE,
        WindowState::Minimized => SW_SHOWMINNOACTIVE,
        WindowState::Maximized => SW_SHOWMAXIMIZED,
    };
    if unsafe { SetWindowPlacement(position.target.hwnd, &native) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let current = capture_position(position.target, screens)?;
    if current.screen != position.screen
        || current.placement.state != position.placement.state
        || current.native.normal_position != position.native.normal_position
    {
        return Err(io::Error::other(errors::RESTORE_FAILED));
    }
    Ok(current.placement)
}
