use super::actions::move_window_rect;
use super::{capture_position, enumerate_screens, is_current, window_placement};
use crate::i18n::errors;
use crate::model::{WindowState, WindowTarget};
use crate::templates::{plan_single, LayoutTemplate, TemplatesError, UndoBatch};
use std::io;

fn template_error(error: TemplatesError) -> io::Error {
    io::Error::other(match error {
        TemplatesError::ScreenTooSmall => errors::SMALL_SCREEN,
        TemplatesError::WindowNotNormal => errors::RESTORE_FIRST,
        TemplatesError::TooFewWindows => errors::NOT_ENOUGH,
    })
}

/// Apply a template to real windows after re-verifying identity and screen state.
/// All target windows are checked before the first `SetWindowPos`; a failed
/// precheck leaves every window untouched.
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
    let planned = plan_single(template, screen, current).map_err(template_error)?;
    let targets = vec![(target, current)];
    let planned = vec![planned];

    let mut before = Vec::with_capacity(targets.len());
    for &(win_target, placement) in &targets {
        let position = capture_position(win_target, &screens)?;
        if position.changed(placement) {
            return Err(io::Error::other(errors::POSITION_CHANGED));
        }
        before.push((win_target, position));
    }

    for ((win_target, _), rect) in targets.iter().zip(planned.iter()) {
        if !is_current(*win_target) {
            return Err(io::Error::other(errors::ARRANGE_STOPPED));
        }
        let after = move_window_rect(win_target.hwnd, *rect)?;
        if after.monitor != screen.monitor
            || after.rect != *rect
            || after.state != WindowState::Normal
        {
            return Err(io::Error::other(errors::POSITION_FAILED));
        }
    }
    Ok((UndoBatch { entries: before }, screen_index))
}
