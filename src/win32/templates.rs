use super::actions::move_window_rect;
use super::{capture_position, enumerate_screens, enumerate_windows, is_current, window_placement};
use crate::i18n::errors;
use crate::model::{Rect, WindowPlacement, WindowState, WindowTarget};
use crate::templates::{
    plan_arrange, plan_single, select_arrange_windows, LayoutTemplate, TemplatesError, UndoBatch,
};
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
    let screens = enumerate_screens()?;
    let current = window_placement(target.hwnd).filter(|_| is_current(target));
    let Some(current) = current else {
        return Err(io::Error::other(errors::STALE));
    };
    let screen_index = crate::templates::target_screen_index(&screens, current.monitor)
        .ok_or_else(|| io::Error::other(errors::SCREEN_CHANGED))?;
    let screen = &screens[screen_index];

    let (targets, planned): (Vec<(WindowTarget, WindowPlacement)>, Vec<Rect>) = if template
        .is_arrangement()
    {
        let windows = enumerate_windows(0, &screens);
        let indices = select_arrange_windows(&windows, &screens, screen_index, Some(target.hwnd));
        if indices.len() < 2 {
            return Err(io::Error::other(errors::NOT_ENOUGH));
        }
        let mut entries = Vec::with_capacity(indices.len());
        let mut originals = Vec::with_capacity(indices.len());
        for index in indices {
            let win_target = windows[index].target();
            let placement = window_placement(win_target.hwnd).filter(|_| is_current(win_target));
            let Some(placement) = placement else {
                return Err(io::Error::other(errors::ARRANGE_STALE));
            };
            if placement.state != WindowState::Normal || placement.monitor != screen.monitor {
                return Err(io::Error::other(errors::ARRANGE_CHANGED));
            }
            entries.push((win_target, placement));
            originals.push(placement.rect);
        }
        let planned =
            plan_arrange(template, screen, entries.len(), &originals).map_err(template_error)?;
        (entries, planned)
    } else {
        if current.state != WindowState::Normal {
            return Err(io::Error::other(errors::RESTORE_FIRST));
        }
        let planned = plan_single(template, screen, current).map_err(template_error)?;
        (vec![(target, current)], vec![planned])
    };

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
