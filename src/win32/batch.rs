use super::actions::move_window_rect;
use super::{capture_position, enumerate_screens, is_current};
use crate::batch::{BatchFailure, BatchFailureKind};
use crate::model::{WindowState, WindowTarget};
use crate::templates::UndoBatch;
use std::io;

/// One planned window: the identity captured at plan time and its rectangle.
/// The plan-time PID is kept so a recycled handle is rejected at execution.
pub(crate) struct BatchMove {
    pub target: WindowTarget,
    pub rect: crate::model::Rect,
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
pub(crate) fn execute_batch(moves: &[BatchMove]) -> io::Result<BatchExecution> {
    if moves.is_empty() {
        return Err(io::Error::other("没有可移动的窗口"));
    }
    let screens = enumerate_screens()?;
    let mut entries = Vec::with_capacity(moves.len());
    for item in moves {
        if !is_current(item.target) {
            return Err(io::Error::other("目标窗口已失效，已取消整组操作"));
        }
        entries.push((item.target, capture_position(item.target, &screens)?));
    }

    let mut failure = None;
    for item in moves {
        let error = if !is_current(item.target) {
            Some((
                BatchFailureKind::InvalidWindow,
                io::Error::other("目标窗口已失效").to_string(),
            ))
        } else {
            move_window_rect(item.target.hwnd, item.rect)
                .err()
                .map(|error| (BatchFailureKind::Failed, error.to_string()))
                .or_else(|| {
                    super::window_placement(item.target.hwnd)
                        .filter(|moved| {
                            moved.rect == item.rect
                                && moved.state == WindowState::Normal
                                && is_current(item.target)
                        })
                        .is_none()
                        .then(|| {
                            (
                                BatchFailureKind::Failed,
                                "设置窗口位置后校验失败".to_string(),
                            )
                        })
                })
        };
        if let Some((kind, message)) = error {
            failure = Some(BatchFailure {
                hwnd: item.target.hwnd,
                kind,
                message,
            });
            break;
        }
    }
    Ok(BatchExecution {
        undo: UndoBatch { entries },
        failure,
    })
}
