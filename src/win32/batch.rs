use super::actions::{move_window_rect, set_window_rect};
use super::{capture_position, enumerate_screens, is_current};
use crate::batch::{BatchFailure, BatchFailureKind};
use crate::i18n::errors;
use crate::model::{Rect, Screen, WindowPlacement, WindowState, WindowTarget};
use crate::templates::{work_area, ArrangeSize, LayoutTemplate, UndoBatch};
use std::io;

/// One planned window: the identity captured at plan time and its rectangle.
/// The plan-time PID is kept so a recycled handle is rejected at execution.
pub(crate) struct BatchMove {
    pub target: WindowTarget,
    pub rect: Rect,
    pub template: Option<LayoutTemplate>,
    pub screen: usize,
    pub arrangement: Option<ArrangeSize>,
}

impl BatchMove {
    fn changes_size(&self, before: Rect) -> bool {
        self.rect.width() != before.width() || self.rect.height() != before.height()
    }

    /// A single-window template only moves and resizes one window, so it may
    /// also place an always-on-top window. Quick arrangement never does.
    fn is_partition(&self) -> bool {
        self.template
            .is_some_and(|template| !template.is_arrangement())
    }

    fn matches_result(&self, moved: WindowPlacement, screens: &[Screen]) -> bool {
        if moved.rect != self.rect || moved.state != WindowState::Normal {
            return false;
        }
        if self.arrangement.is_none() {
            return true;
        }
        let Some(target) = screens.get(self.screen) else {
            return false;
        };
        let area = work_area(target);
        let inside = if self.template == Some(LayoutTemplate::Cascade) {
            area.contains(self.rect.left, self.rect.top)
        } else {
            area.contains(self.rect.left, self.rect.top)
                && self.rect.right <= area.right
                && self.rect.bottom <= area.bottom
        };
        (self.is_partition() || !moved.topmost) && moved.monitor == target.monitor && inside
    }

    fn apply_arrangement(
        &self,
        before: super::WindowPosition,
        screen: &Screen,
    ) -> io::Result<WindowPlacement> {
        let restored = before.restore_for_arrange(self.is_partition())?;
        let resize = self.changes_size(restored.rect);
        if resize && !super::windows::is_resizable(self.target.hwnd) {
            return Err(io::Error::other(errors::ARRANGE_CHANGED));
        }
        let moved = set_window_rect(self.target.hwnd, self.rect, resize)?;
        // Per-monitor-aware applications may apply WM_DPICHANGED's suggested
        // bounds during the move. Repeat the exact request on the new screen.
        if restored.monitor != screen.monitor
            && moved.monitor == screen.monitor
            && moved.rect != self.rect
            && moved.state == WindowState::Normal
            && !moved.topmost
            && self.arrangement.is_some_and(|size| size.resizable)
            && is_current(self.target)
            && super::windows::is_resizable(self.target.hwnd)
        {
            return set_window_rect(self.target.hwnd, self.rect, true);
        }
        Ok(moved)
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
            return Err(io::Error::other(if item.arrangement.is_some() {
                errors::ARRANGE_STALE
            } else {
                errors::STALE_BATCH
            }));
        };
        let mut before = capture_position(item.target, &screens)?;
        let placement = before.placement();
        if let Some(size) = item.arrangement {
            let Some(target) = screens.get(item.screen) else {
                return Err(io::Error::other(errors::ARRANGE_CHANGED));
            };
            before.preserve_z_order = placement.state != WindowState::Normal;
            let template_changed = item.template.is_some_and(|template| {
                !template.is_arrangement()
                    && crate::templates::plan_single(template, target, size) != Ok(item.rect)
            });
            if placement.state != window.state
                || (placement.topmost && !item.is_partition())
                || placement.rect != window.rect
                || window.screen != item.screen
                || before.normal_rect() != size.normal
                || super::arrange_size(window, target) != Some(size)
                || template_changed
                || (item.changes_size(size.normal)
                    && !super::windows::is_resizable(item.target.hwnd))
                || screens.get(window.screen).map(|screen| screen.monitor)
                    != Some(placement.monitor)
            {
                return Err(io::Error::other(errors::ARRANGE_CHANGED));
            }
        } else if placement.state != WindowState::Normal {
            return Err(io::Error::other(errors::PREVIEW_CHANGED));
        } else if item.template.is_some() {
            // A single-window template always carries the size plan it was
            // computed with, so the arrangement branch above re-verifies it.
            return Err(io::Error::other(errors::PREVIEW_CHANGED));
        }
        entries.push((item.target, before));
    }

    if moves[0].template == Some(LayoutTemplate::Cascade) {
        let participants: Vec<_> = moves.iter().filter_map(&managed).cloned().collect();
        let order = super::window_z_order(&participants);
        if !order.is_some_and(|targets| {
            targets
                .iter()
                .copied()
                .eq(moves.iter().map(|item| item.target))
        }) {
            return Err(io::Error::other(errors::ARRANGE_CHANGED));
        }
    }
    let mut failure = None;
    for (index, item) in moves.iter().enumerate() {
        let before = entries[index].1.placement();
        let arrangement = item.arrangement.is_some();
        let error = if managed(item).is_none() {
            Some((
                BatchFailureKind::InvalidWindow,
                io::Error::other(errors::STALE),
            ))
        } else if arrangement
            && (super::window_placement(item.target.hwnd) != Some(before)
                || (item.changes_size(entries[index].1.normal_rect())
                    && !super::windows::is_resizable(item.target.hwnd)))
        {
            Some((
                BatchFailureKind::InvalidWindow,
                io::Error::other(errors::ARRANGE_CHANGED),
            ))
        } else {
            let result = if arrangement {
                item.apply_arrangement(entries[index].1, &screens[item.screen])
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
fn arrange_readback_requires_exact_bounds_inside_the_target_work_area() {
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
            left: -720,
            top: 8,
            right: -20,
            bottom: 508,
        },
        template: None,
        screen: 0,
        arrangement: Some(ArrangeSize::flexible(screens[0].rect)),
    };
    let moved = WindowPlacement {
        rect: item.rect,
        monitor: 1,
        state: WindowState::Normal,
        topmost: false,
    };
    assert!(item.matches_result(moved, &screens));
    assert!(!item.changes_size(Rect {
        left: 0,
        top: 0,
        right: 700,
        bottom: 500
    }));
    assert!(item.changes_size(screens[0].rect));
    assert!(!item.matches_result(
        WindowPlacement {
            monitor: 2,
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

#[test]
fn arrange_readback_allows_cascade_overflow_with_top_left_inside_work_area() {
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
    let overflow = Rect {
        left: -720,
        top: 8,
        right: 980,
        bottom: 948,
    };
    let item_for = |rect: Rect, template: LayoutTemplate| BatchMove {
        target: WindowTarget { hwnd: 1, pid: 1 },
        rect,
        template: Some(template),
        screen: 0,
        arrangement: Some(ArrangeSize::flexible(Rect {
            left: 0,
            top: 0,
            right: 1700,
            bottom: 940,
        })),
    };
    let item = item_for(overflow, LayoutTemplate::Cascade);
    let moved = WindowPlacement {
        rect: overflow,
        monitor: 1,
        state: WindowState::Normal,
        topmost: false,
    };
    assert!(item.matches_result(moved, &screens));
    assert!(!item_for(overflow, LayoutTemplate::Stack).matches_result(moved, &screens));
    let inside = Rect {
        left: -9,
        top: 591,
        ..overflow
    };
    let inside_moved = WindowPlacement {
        rect: inside,
        ..moved
    };
    assert!(item_for(inside, LayoutTemplate::Cascade).matches_result(inside_moved, &screens));
    for rect in [Rect { left: -8, ..inside }, Rect { top: 592, ..inside }] {
        assert!(!item_for(rect, LayoutTemplate::Cascade)
            .matches_result(WindowPlacement { rect, ..moved }, &screens));
    }
}
