//! Pure multi-selection state and batch move/restore planning.
#![forbid(unsafe_code)]

use crate::model::{Rect, Screen, WindowInfo, WindowPlacement, WindowState, WindowTarget};
use std::collections::BTreeSet;

pub mod range;
pub use range::RangeSelection;

pub const MAX_BATCH_WINDOWS: usize = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BatchSelection {
    Single,
    Toggle,
    Range,
    AddRange,
}

/// Selected window handles. A single selection is the set with one handle.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MultiSelect {
    handles: BTreeSet<usize>,
}

impl MultiSelect {
    pub fn apply(&mut self, hwnd: usize, selection: BatchSelection) {
        match selection {
            BatchSelection::Single => {
                self.handles.clear();
                self.handles.insert(hwnd);
            }
            BatchSelection::Toggle => {
                if !self.handles.insert(hwnd) {
                    self.handles.remove(&hwnd);
                }
            }
            BatchSelection::Range | BatchSelection::AddRange => {}
        }
    }

    pub fn set_range(&mut self, range: &[usize], additive: bool) {
        if !additive {
            self.handles.clear();
        }
        self.handles.extend(range.iter().copied());
    }

    pub fn retains_existing(&mut self, windows: &[WindowInfo]) {
        let valid: BTreeSet<usize> = windows.iter().map(|win| win.hwnd).collect();
        self.handles.retain(|hwnd| valid.contains(hwnd));
    }

    pub fn is_selected(&self, hwnd: usize) -> bool {
        self.handles.contains(&hwnd)
    }

    pub fn count(&self) -> usize {
        self.handles.len()
    }

    pub fn is_empty(&self) -> bool {
        self.handles.is_empty()
    }

    pub fn handles(&self) -> impl Iterator<Item = usize> + '_ {
        self.handles.iter().copied()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BatchPlanError {
    TooFewWindows,
    TooManyWindows,
    InvalidScreen,
    /// Handles that are missing from the window list or not in the normal state.
    MissingWindows(Vec<usize>),
}

/// One window in a confirmed batch plan, kept for the preview and the report.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlannedWindow {
    pub target: WindowTarget,
    pub title: String,
    pub screen: usize,
    pub rect: Rect,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BatchPlanResult {
    Planned(Vec<PlannedWindow>),
    Failed(BatchPlanError),
}

/// Collect the selected windows in selection order, rejecting any handle that is
/// missing or not in the normal state before geometry is computed.
fn selected_windows<'a>(
    windows: &'a [WindowInfo],
    handles: &[usize],
) -> Result<Vec<&'a WindowInfo>, BatchPlanError> {
    if handles.len() < 2 {
        return Err(BatchPlanError::TooFewWindows);
    }
    if handles.len() > MAX_BATCH_WINDOWS {
        return Err(BatchPlanError::TooManyWindows);
    }
    let mut selected = Vec::with_capacity(handles.len());
    for hwnd in handles {
        let Some(win) = windows.iter().find(|win| win.hwnd == *hwnd) else {
            return Err(BatchPlanError::MissingWindows(vec![*hwnd]));
        };
        if win.state != WindowState::Normal {
            return Err(BatchPlanError::MissingWindows(vec![*hwnd]));
        }
        selected.push(win);
    }
    Ok(selected)
}

/// Move every selected window to `screen_index`, keeping its size and centering
/// it the same way a single list drop does.
pub fn plan_batch_moves(
    windows: &[WindowInfo],
    handles: &[usize],
    screens: &[Screen],
    screen_index: usize,
) -> BatchPlanResult {
    let Some(screen) = screens.get(screen_index) else {
        return BatchPlanResult::Failed(BatchPlanError::InvalidScreen);
    };
    let planned = match selected_windows(windows, handles) {
        Ok(selected) => selected
            .into_iter()
            .map(|win| PlannedWindow {
                target: win.target(),
                title: win.title.clone(),
                screen: screen_index,
                rect: centered(win.rect, &screen.rect),
            })
            .collect(),
        Err(error) => return BatchPlanResult::Failed(error),
    };
    BatchPlanResult::Planned(planned)
}

/// Apply a single-window template to each selected window on its own display.
/// Arrangement templates are excluded: they pick their own window set.
pub fn plan_batch_templates(
    windows: &[WindowInfo],
    handles: &[usize],
    screens: &[Screen],
    template: crate::templates::LayoutTemplate,
) -> BatchPlanResult {
    if template.is_arrangement() {
        return BatchPlanResult::Failed(BatchPlanError::TooFewWindows);
    }
    let planned = match selected_windows(windows, handles) {
        Ok(selected) => {
            let mut planned = Vec::with_capacity(selected.len());
            for win in selected {
                let Some(screen) = screens.get(win.screen) else {
                    return BatchPlanResult::Failed(BatchPlanError::InvalidScreen);
                };
                let placement = WindowPlacement {
                    rect: win.rect,
                    monitor: screen.monitor,
                    state: WindowState::Normal,
                    topmost: win.topmost,
                };
                let Ok(rect) = crate::templates::plan_single(template, screen, placement) else {
                    return BatchPlanResult::Failed(BatchPlanError::MissingWindows(vec![win.hwnd]));
                };
                planned.push(PlannedWindow {
                    target: win.target(),
                    title: win.title.clone(),
                    screen: win.screen,
                    rect,
                });
            }
            planned
        }
        Err(error) => return BatchPlanResult::Failed(error),
    };
    BatchPlanResult::Planned(planned)
}

fn centered(current: Rect, screen: &Rect) -> Rect {
    let left = screen.left + (screen.width() - current.width()) / 2;
    let top = screen.top + (screen.height() - current.height()) / 2;
    Rect {
        left,
        top,
        right: left + current.width(),
        bottom: top + current.height(),
    }
}

/// A saved window: identity hints plus the rectangle to restore.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WindowSnapshot {
    pub hwnd: usize,
    pub title: String,
    pub program: String,
    pub screen: usize,
    pub rect: Rect,
    pub state: WindowState,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LayoutSnapshot {
    pub windows: Vec<WindowSnapshot>,
}

impl LayoutSnapshot {
    pub fn from_windows(windows: &[WindowInfo]) -> Self {
        Self {
            windows: windows
                .iter()
                .filter(|win| win.state == WindowState::Normal)
                .map(|win| WindowSnapshot {
                    hwnd: win.hwnd,
                    title: win.title.clone(),
                    program: win.program.clone(),
                    screen: win.screen,
                    rect: win.rect,
                    state: win.state,
                })
                .collect(),
        }
    }
}

/// How one saved window resolves against the current desktop.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MatchResult {
    /// The same handle is still alive, or exactly one window shares the title.
    Matched(usize),
    /// More than one window shares the saved title; the user must choose.
    Ambiguous(Vec<usize>),
    NoMatch,
}

pub fn match_snapshot(saved: &WindowSnapshot, candidates: &[WindowInfo]) -> MatchResult {
    if let Some(win) = candidates.iter().find(|win| win.hwnd == saved.hwnd) {
        return MatchResult::Matched(win.hwnd);
    }
    let by_title: Vec<usize> = candidates
        .iter()
        .filter(|win| win.program == saved.program && win.title == saved.title)
        .map(|win| win.hwnd)
        .collect();
    match by_title.as_slice() {
        [hwnd] => MatchResult::Matched(*hwnd),
        [] => MatchResult::NoMatch,
        _ => MatchResult::Ambiguous(by_title),
    }
}

/// One line of the restore preview. `ambiguous` lists candidate handles the
/// user can pick from; `matched` is the handle that will be moved on confirm.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RestoreItem {
    pub saved: WindowSnapshot,
    pub matched: Option<usize>,
    pub ambiguous: Vec<usize>,
}

pub fn plan_restore(snapshot: &LayoutSnapshot, candidates: &[WindowInfo]) -> Vec<RestoreItem> {
    // Pass 1: a live window may be claimed by one saved window only, and a
    // saved window that still exists by handle always wins its own window.
    let mut taken: BTreeSet<usize> = BTreeSet::new();
    let items: Vec<RestoreItem> = snapshot
        .windows
        .iter()
        .map(|saved| {
            let matched = match match_snapshot(saved, candidates) {
                MatchResult::Matched(hwnd) if candidates.iter().any(|win| win.hwnd == hwnd) => {
                    taken.insert(hwnd).then_some(hwnd)
                }
                _ => None,
            };
            RestoreItem {
                saved: saved.clone(),
                matched,
                ambiguous: Vec::new(),
            }
        })
        .collect();
    // Pass 2: unresolved saved windows match by title among the windows that
    // were not claimed by identity. Several candidates stay ambiguous.
    items
        .into_iter()
        .map(|mut item| {
            if item.matched.is_none() {
                let free: Vec<WindowInfo> = candidates
                    .iter()
                    .filter(|win| !taken.contains(&win.hwnd))
                    .cloned()
                    .collect();
                match match_snapshot(&item.saved, &free) {
                    MatchResult::Matched(hwnd) => {
                        taken.insert(hwnd);
                        item.matched = Some(hwnd);
                    }
                    MatchResult::Ambiguous(handles) => item.ambiguous = handles,
                    MatchResult::NoMatch => {}
                }
            }
            item
        })
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BatchFailureKind {
    InvalidWindow,
    Failed,
}

#[derive(Debug)]
pub struct BatchFailure {
    pub hwnd: usize,
    pub kind: BatchFailureKind,
    pub error: std::io::Error,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screen(index: usize) -> Screen {
        Screen {
            monitor: index + 1,
            rect: Rect {
                left: 1920 * index as i32,
                top: 0,
                right: 1920 * (index as i32 + 1),
                bottom: 1080,
            },
            primary: index == 0,
            work_rect: None,
            dpi: 96,
        }
    }

    fn window(hwnd: usize, screen_index: usize) -> WindowInfo {
        WindowInfo {
            hwnd,
            pid: 7,
            title: format!("Window {hwnd}"),
            program: "fixture.exe".into(),
            screen: screen_index,
            rect: Rect {
                left: 1920 * screen_index as i32 + 10,
                top: 20,
                right: 1920 * screen_index as i32 + 330,
                bottom: 220,
            },
            state: WindowState::Normal,
            topmost: false,
        }
    }

    #[test]
    fn toggle_adds_and_removes_while_single_replaces_the_set() {
        let mut selection = MultiSelect::default();
        selection.apply(1, BatchSelection::Single);
        selection.apply(2, BatchSelection::Toggle);
        assert_eq!(selection.handles().collect::<Vec<_>>(), [1, 2]);
        selection.apply(1, BatchSelection::Toggle);
        assert_eq!(selection.handles().collect::<Vec<_>>(), [2]);
        selection.apply(3, BatchSelection::Single);
        assert_eq!(selection.handles().collect::<Vec<_>>(), [3]);
        assert_eq!(selection.count(), 1);
    }

    #[test]
    fn refresh_drops_only_windows_that_disappeared() {
        let mut selection = MultiSelect::default();
        for hwnd in [1, 2, 3] {
            selection.apply(hwnd, BatchSelection::Toggle);
        }
        selection.retains_existing(&[window(1, 0), window(3, 0)]);
        assert_eq!(selection.handles().collect::<Vec<_>>(), [1, 3]);
        selection.retains_existing(&[]);
        assert!(selection.is_empty());
    }

    #[test]
    fn batch_move_keeps_size_and_centers_every_window_on_the_target_screen() {
        let screens = [screen(0), screen(1)];
        let windows = [window(1, 0), window(2, 1)];
        let planned = match plan_batch_moves(&windows, &[1, 2], &screens, 1) {
            BatchPlanResult::Planned(planned) => planned,
            other => panic!("unexpected plan: {other:?}"),
        };
        assert_eq!(planned.len(), 2);
        for (item, source) in planned.iter().zip(&windows) {
            assert_eq!(item.rect.width(), source.rect.width());
            assert_eq!(item.rect.height(), source.rect.height());
            assert_eq!(
                item.rect.left + item.rect.width() / 2,
                screens[1].rect.left + screens[1].rect.width() / 2
            );
            assert_eq!(item.screen, 1);
        }
    }

    #[test]
    fn batch_plan_rejects_missing_non_normal_and_invalid_targets() {
        let screens = [screen(0), screen(1)];
        let windows = [window(1, 0), window(2, 0)];
        assert_eq!(
            plan_batch_moves(&windows, &[1], &screens, 0),
            BatchPlanResult::Failed(BatchPlanError::TooFewWindows)
        );
        assert_eq!(
            plan_batch_moves(&windows, &[1, 9], &screens, 0),
            BatchPlanResult::Failed(BatchPlanError::MissingWindows(vec![9]))
        );
        let mut maximized = windows.clone();
        maximized[1].state = WindowState::Maximized;
        assert_eq!(
            plan_batch_moves(&maximized, &[1, 2], &screens, 0),
            BatchPlanResult::Failed(BatchPlanError::MissingWindows(vec![2]))
        );
        assert_eq!(
            plan_batch_moves(&windows, &[1, 2], &screens, 5),
            BatchPlanResult::Failed(BatchPlanError::InvalidScreen)
        );
        let many: Vec<usize> = (1..=MAX_BATCH_WINDOWS + 1).collect();
        let many_windows: Vec<WindowInfo> = many.iter().map(|&h| window(h, 0)).collect();
        assert_eq!(
            plan_batch_moves(&many_windows, &many, &screens, 0),
            BatchPlanResult::Failed(BatchPlanError::TooManyWindows)
        );
    }

    #[test]
    fn batch_template_applies_the_same_slot_to_each_window() {
        use crate::templates::LayoutTemplate;
        let screens = [screen(0)];
        let windows = [window(1, 0), window(2, 0)];
        let planned =
            match plan_batch_templates(&windows, &[2, 1], &screens, LayoutTemplate::RightHalf) {
                BatchPlanResult::Planned(planned) => planned,
                other => panic!("unexpected plan: {other:?}"),
            };
        assert_eq!(planned[0].target.hwnd, 2);
        assert_eq!(planned[0].rect, planned[1].rect);
        assert_eq!(planned[0].rect.right, screens[0].rect.right - 8);
        assert_eq!(
            plan_batch_templates(&windows, &[1, 2], &screens, LayoutTemplate::Cascade),
            BatchPlanResult::Failed(BatchPlanError::TooFewWindows)
        );
    }

    #[test]
    fn restore_prefers_the_live_handle_then_a_unique_title() {
        let saved = LayoutSnapshot::from_windows(&[window(1, 0)]);
        let mut renamed = window(1, 0);
        renamed.title = "Renamed".into();
        assert_eq!(
            plan_restore(&saved, &[renamed.clone()]),
            vec![RestoreItem {
                saved: saved.windows[0].clone(),
                matched: Some(1),
                ambiguous: Vec::new(),
            }]
        );
        let mut replaced = window(5, 0);
        replaced.title = "Window 1".into();
        assert_eq!(
            plan_restore(&saved, &[replaced.clone()])[0].matched,
            Some(5)
        );
        assert_eq!(plan_restore(&saved, &[])[0].matched, None);
    }

    #[test]
    fn restore_marks_duplicate_titles_as_ambiguous_instead_of_guessing() {
        let saved = LayoutSnapshot::from_windows(&[window(1, 0)]);
        let mut first = window(5, 0);
        first.title = "Window 1".into();
        let mut second = window(6, 0);
        second.title = "Window 1".into();
        let item = &plan_restore(&saved, &[first, second])[0];
        assert_eq!(item.matched, None);
        assert_eq!(item.ambiguous, [5, 6]);
        assert_eq!(
            LayoutSnapshot::from_windows(&[{
                let mut win = window(1, 0);
                win.state = WindowState::Minimized;
                win
            }])
            .windows
            .len(),
            0
        );
    }

    #[test]
    fn restore_never_assigns_one_live_window_to_two_saved_windows() {
        // Both saved windows carry the same title, but only 11 is still alive.
        let mut first = window(11, 0);
        first.title = "Same".into();
        let mut second = window(22, 0);
        second.title = "Same".into();
        let saved = LayoutSnapshot::from_windows(&[first.clone(), second]);
        let items = plan_restore(&saved, &[first.clone()]);
        assert_eq!(
            items[0].matched,
            Some(11),
            "the live handle keeps its own entry"
        );
        assert_eq!(
            items[1].matched, None,
            "the same window cannot be claimed twice"
        );
        assert!(items[1].ambiguous.is_empty());
        // An ambiguous list never contains a window already claimed by identity.
        let mut other = window(33, 0);
        other.title = "Same".into();
        let mut duplicate = other.clone();
        duplicate.hwnd = 44;
        let items = plan_restore(&saved, &[first, other, duplicate]);
        assert_eq!(items[0].matched, Some(11));
        assert_eq!(items[1].ambiguous, [33, 44]);
    }
}
