use super::actions::move_window_rect;
use super::{capture_position, enumerate_screens, is_current};
use crate::batch::{BatchFailure, BatchFailureKind};
use crate::i18n::errors;
use crate::model::{WindowState, WindowTarget};
use crate::templates::UndoBatch;
use std::io;

/// One planned window: the identity captured at plan time and its rectangle.
/// The plan-time PID is kept so a recycled handle is rejected at execution.
pub(crate) struct BatchMove {
    pub target: WindowTarget,
    pub rect: crate::model::Rect,
    pub template: Option<crate::templates::LayoutTemplate>,
    pub screen: usize,
    pub require_normal: bool,
    pub expected_monitor: Option<usize>,
}

pub(crate) struct BatchExecution {
    /// Every window's position before the first `SetWindowPos`, in plan order.
    pub undo: UndoBatch,
    /// The first window that could not be completed. Windows after it are untouched.
    pub failure: Option<BatchFailure>,
}

/// Move a batch in plan order. All positions are captured before the first
/// move; a failed capture cancels the whole batch without touching a window.
/// Once a move fails, the remaining windows are left alone so the caller can
/// report exactly which item failed and which ones were skipped.
pub(crate) fn execute_batch(
    moves: &[BatchMove],
    preview_screens: &[crate::model::Screen],
    windows: &[crate::model::WindowInfo],
    rules: &[crate::ignore::IgnoreRule],
) -> io::Result<BatchExecution> {
    if moves.is_empty() {
        return Err(io::Error::other(errors::EMPTY_BATCH));
    }
    let screens = enumerate_screens()?;
    if screens != preview_screens {
        return Err(io::Error::other(errors::PREVIEW_CHANGED));
    }
    // A title can start matching an ignore rule between preview and confirmation.
    let managed = |item: &BatchMove| {
        windows
            .iter()
            .find(|win| win.target() == item.target && super::is_managed(win, rules))
    };
    let mut entries = Vec::with_capacity(moves.len());
    for item in moves {
        let Some(window) = managed(item) else {
            return Err(io::Error::other(if item.expected_monitor.is_some() {
                errors::ARRANGE_STALE
            } else {
                errors::STALE_BATCH
            }));
        };
        let before = capture_position(item.target, &screens)?;
        let placement = before.placement();
        if item.require_normal && placement.state != WindowState::Normal {
            return Err(io::Error::other(if item.expected_monitor.is_some() {
                errors::ARRANGE_CHANGED
            } else {
                errors::PREVIEW_CHANGED
            }));
        }
        if item.expected_monitor.is_some()
            && (placement.topmost
                || placement.rect != window.rect
                || screens.get(window.screen).map(|screen| screen.monitor)
                    != Some(placement.monitor))
        {
            return Err(io::Error::other(errors::ARRANGE_CHANGED));
        }
        if let Some(template) = item.template {
            let screen = screens.iter().find(|s| s.monitor == placement.monitor);
            let planned = screen
                .filter(|screen| Some(*screen) == preview_screens.get(item.screen))
                .and_then(|screen| crate::templates::plan_single(template, screen, placement).ok());
            if planned != Some(item.rect) {
                return Err(io::Error::other(errors::PREVIEW_CHANGED));
            }
        }
        entries.push((item.target, before));
    }

    let mut failure = None;
    for (index, item) in moves.iter().enumerate() {
        let error = if managed(item).is_none() {
            Some((
                BatchFailureKind::InvalidWindow,
                io::Error::other(errors::STALE),
            ))
        } else {
            move_window_rect(item.target.hwnd, item.rect)
                .err()
                .map(|error| (BatchFailureKind::Failed, error))
                .or_else(|| {
                    super::window_placement(item.target.hwnd)
                        .filter(|moved| {
                            moved.rect == item.rect
                                && moved.state == WindowState::Normal
                                && item
                                    .expected_monitor
                                    .is_none_or(|monitor| moved.monitor == monitor)
                                && (item.expected_monitor.is_none() || !moved.topmost)
                                && is_current(item.target)
                        })
                        .is_none()
                        .then(|| {
                            (
                                BatchFailureKind::Failed,
                                io::Error::other(errors::POSITION_FAILED),
                            )
                        })
                })
        };
        if let Some((kind, error)) = error {
            // A failed move may have partially changed its window, but undo must
            // never include later items or a target rejected before its move.
            entries.truncate(index + usize::from(kind == BatchFailureKind::Failed));
            failure = Some(BatchFailure {
                hwnd: item.target.hwnd,
                kind,
                error,
            });
            break;
        }
    }
    Ok(BatchExecution {
        undo: UndoBatch { entries },
        failure,
    })
}
