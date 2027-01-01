use super::actions::set_window_rect;
use super::{arrange_size, capture_position, enumerate_screens, is_current, window_placement};
use crate::i18n::errors;
use crate::model::{WindowInfo, WindowState, WindowTarget};
use crate::templates::{plan_single, LayoutTemplate, TemplatesError, UndoBatch};
use std::io;

fn template_error(error: TemplatesError) -> io::Error {
    io::Error::other(match error {
        TemplatesError::ScreenTooSmall => errors::SMALL_SCREEN,
        TemplatesError::InvalidBounds => errors::INVALID_BOUNDS,
        TemplatesError::TooFewWindows => errors::NOT_ENOUGH,
    })
}

/// Apply a template to real windows after re-verifying identity and screen state.
/// All target windows are checked before the first `SetWindowPos`; a failed
/// precheck leaves every window untouched.
///
/// Only a normal window is placed here. A maximized or minimized window goes
/// through the preview, which restores it only after an explicit confirmation.
pub(crate) fn apply_template(
    template: LayoutTemplate,
    target: WindowTarget,
) -> io::Result<(UndoBatch, usize)> {
    if template.is_arrangement() {
        return Err(io::Error::other(errors::NOT_ENOUGH));
    }
    let screens = enumerate_screens()?;
    let current = window_placement(target.hwnd).filter(|_| is_current(target));
    let Some(current) = current else {
        return Err(io::Error::other(errors::STALE));
    };
    let screen_index = crate::templates::target_screen_index(&screens, current.monitor)
        .ok_or_else(|| io::Error::other(errors::SCREEN_CHANGED))?;
    let screen = &screens[screen_index];

    if current.state != WindowState::Normal {
        return Err(io::Error::other(errors::RESTORE_FIRST));
    }
    let win = WindowInfo {
        hwnd: target.hwnd,
        pid: target.pid,
        title: String::new(),
        program: String::new(),
        screen: screen_index,
        rect: current.rect,
        state: current.state,
        topmost: current.topmost,
    };
    let size =
        arrange_size(&win, screen).ok_or_else(|| io::Error::other(errors::INVALID_BOUNDS))?;
    let planned = plan_single(template, screen, size).map_err(template_error)?;
    let before = capture_position(target, &screens)?;
    if before.placement() != current {
        return Err(io::Error::other(errors::POSITION_CHANGED));
    }
    if !is_current(target) {
        return Err(io::Error::other(errors::ARRANGE_STOPPED));
    }
    let resize =
        planned.width() != current.rect.width() || planned.height() != current.rect.height();
    if resize && !super::windows::is_resizable(target.hwnd) {
        return Err(io::Error::other(errors::ARRANGE_CHANGED));
    }
    let after = set_window_rect(target.hwnd, planned, resize)?;
    if after.monitor != screen.monitor
        || after.rect != planned
        || after.state != WindowState::Normal
        || !is_current(target)
    {
        return Err(io::Error::other(errors::POSITION_FAILED));
    }
    Ok((
        UndoBatch {
            entries: vec![(target, before)],
        },
        screen_index,
    ))
}
