use super::actions::{move_window_rect, set_window_rect};
use super::{capture_position, enumerate_screens, is_current};
use crate::batch::{BatchFailure, BatchFailureKind};
use crate::i18n::errors;
use crate::model::{Rect, Screen, WindowPlacement, WindowState, WindowTarget};
use crate::templates::UndoBatch;
use std::io;

/// One planned window: the identity captured at plan time and its rectangle.
/// The plan-time PID is kept so a recycled handle is rejected at execution.
pub(crate) struct BatchMove {
    pub target: WindowTarget,
    pub rect: Rect,
    pub template: Option<crate::templates::LayoutTemplate>,
    pub screen: usize,
    pub require_normal: bool,
    pub expected_monitor: Option<usize>,
}

impl BatchMove {
    fn changes_size(&self, before: Rect) -> bool {
        self.rect.width() != before.width() || self.rect.height() != before.height()
    }

    fn matches_result(&self, moved: WindowPlacement, screens: &[Screen]) -> bool {
        if moved.rect != self.rect || moved.state != WindowState::Normal {
            return false;
        }
        let Some(monitor) = self.expected_monitor else {
            return true;
        };
        let Some(target) = screens.get(self.screen) else {
            return false;
        };
        if moved.topmost
            || target.monitor != monitor
            || !target.rect.contains(self.rect.left, self.rect.top)
        {
            return false;
        }
        // MonitorFromWindow uses the largest intersection. A correctly positioned
        // oversized window can therefore belong to the adjacent monitor.
        moved.monitor == monitor
            || ((self.rect.right > target.rect.right || self.rect.bottom > target.rect.bottom)
                && screens
                    .iter()
                    .any(|s| s.monitor == moved.monitor && s.rect.intersects(&self.rect)))
    }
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
    preview_screens: &[Screen],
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
                || (item.changes_size(placement.rect) && !super::is_resizable(item.target.hwnd))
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
        let before = entries[index].1.placement();
        let resize = item.changes_size(before.rect);
        let arrangement = item.expected_monitor.is_some();
        let error = if managed(item).is_none() {
            Some((
                BatchFailureKind::InvalidWindow,
                io::Error::other(errors::STALE),
            ))
        } else if arrangement
            && (super::window_placement(item.target.hwnd) != Some(before)
                || (resize && !super::is_resizable(item.target.hwnd)))
        {
            Some((
                BatchFailureKind::InvalidWindow,
                io::Error::other(errors::ARRANGE_CHANGED),
            ))
        } else {
            let result = if arrangement {
                set_window_rect(item.target.hwnd, item.rect, resize)
            } else {
                move_window_rect(item.target.hwnd, item.rect)
            };
            match result {
                Ok(moved) if item.matches_result(moved, &screens) && is_current(item.target) => {
                    None
                }
                Ok(_) => Some((
                    BatchFailureKind::Failed,
                    io::Error::other(errors::POSITION_FAILED),
                )),
                Err(error) => Some((BatchFailureKind::Failed, error)),
            }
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

#[test]
fn arrange_readback_accepts_exact_overflow_on_an_adjacent_monitor_only() {
    let screens = [1, 2].map(|monitor| Screen {
        monitor,
        primary: monitor == 1,
        work_rect: None,
        dpi: 96,
        rect: Rect {
            left: (monitor as i32 - 2) * 800,
            top: 0,
            right: (monitor as i32 - 1) * 800,
            bottom: 600,
        },
    });
    let item = BatchMove {
        target: WindowTarget { hwnd: 1, pid: 1 },
        rect: Rect {
            left: -200,
            top: 8,
            right: 500,
            bottom: 708,
        },
        template: None,
        screen: 0,
        require_normal: true,
        expected_monitor: Some(1),
    };
    let moved = WindowPlacement {
        rect: item.rect,
        monitor: 2,
        state: WindowState::Normal,
        topmost: false,
    };
    assert!(item.matches_result(moved, &screens));
    assert!(!item.changes_size(Rect {
        left: 0,
        top: 0,
        right: 700,
        bottom: 700
    }));
    assert!(item.changes_size(screens[0].rect));
    assert!(!item.matches_result(
        WindowPlacement {
            monitor: 3,
            ..moved
        },
        &screens
    ));
    assert!(!item.matches_result(
        WindowPlacement {
            topmost: true,
            ..moved
        },
        &screens
    ));
    assert!(!item.matches_result(
        WindowPlacement {
            state: WindowState::Maximized,
            ..moved
        },
        &screens
    ));
    assert!(!item.matches_result(
        WindowPlacement {
            rect: Rect {
                right: 0,
                ..moved.rect
            },
            ..moved
        },
        &screens
    ));
}
