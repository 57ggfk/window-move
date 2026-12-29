use super::{App, Message};
use crate::batch::{
    plan_batch_moves, plan_batch_templates, BatchFailure, BatchPlanError, BatchPlanResult,
    BatchSelection, LayoutSnapshot, MultiSelect, PlannedWindow, RestoreItem,
};
use crate::templates::LayoutTemplate;
use crate::win32::BatchMove;

/// Multi-selection plus the one pending batch preview.
#[derive(Clone, Debug, Default)]
pub(super) struct BatchState {
    pub(super) selected: MultiSelect,
    /// Saved for this process only; never written to disk.
    pub(super) layout_snapshot: Option<LayoutSnapshot>,
    /// A preview blocks further selection changes until it is confirmed or cancelled.
    pub(super) preview: Option<BatchPreview>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum BatchKind {
    Move,
    Template(LayoutTemplate),
    Restore,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct BatchPreview {
    pub(super) kind: BatchKind,
    pub(super) screen: usize,
    pub(super) windows: Vec<PlannedWindow>,
    /// Saved windows that could not be matched or need the user's choice.
    pub(super) unresolved: Vec<RestoreItem>,
}

impl App {
    pub(super) fn multi_select(&self) -> &MultiSelect {
        &self.multi_select.selected
    }

    pub(super) fn batch_preview(&self) -> Option<&BatchPreview> {
        self.multi_select.preview.as_ref()
    }

    pub(super) fn selected_handles(&self) -> Vec<usize> {
        self.multi_select.selected.handles().collect()
    }

    /// True when more than one window is selected and a batch command applies.
    pub(super) fn is_batch_selection(&self) -> bool {
        self.multi_select.selected.count() > 1
    }

    /// A plain click selects one window; Ctrl+click toggles one window.
    /// A pending preview is cancelled by either kind of click.
    pub(super) fn select_window(&mut self, hwnd: usize, extended: bool) {
        self.template_menu.cancel();
        self.multi_select.preview = None;
        self.multi_select.selected.apply(
            hwnd,
            if extended {
                BatchSelection::Toggle
            } else {
                BatchSelection::Single
            },
        );
        self.selected = if self.multi_select.selected.is_selected(hwnd) {
            Some(hwnd)
        } else {
            self.multi_select.selected.handles().next()
        };
        self.status.clear();
    }

    /// Drop handles whose windows disappeared; keep the rest across refreshes.
    pub(super) fn refresh_multi_select(&mut self) {
        self.multi_select.selected.retains_existing(&self.windows);
        if self.multi_select.selected.is_empty() {
            self.multi_select.preview = None;
        }
    }

    pub(super) fn cancel_batch(&mut self) {
        if self.multi_select.preview.take().is_some() {
            self.status.clear();
        }
    }

    fn batch_target_screen(&self) -> usize {
        let cursor = crate::win32::cursor_position()
            .ok()
            .and_then(|point| super::commands::screen_at_cursor(&self.screens, point))
            .map(|(index, _)| index);
        crate::templates::target_screen_index(
            &self.screens,
            cursor,
            self.selected_window().map(|win| win.screen),
        )
        .unwrap_or(0)
    }

    pub(super) fn preview_batch_move(&mut self, screen: usize) {
        self.menu.cancel();
        let result = plan_batch_moves(
            &self.windows,
            &self.selected_handles(),
            &self.screens,
            screen,
        );
        self.set_batch_preview(result, BatchKind::Move, screen);
    }

    pub(super) fn preview_batch_template(&mut self, template: LayoutTemplate) {
        self.menu.cancel();
        let screen = self.batch_target_screen();
        let result = plan_batch_templates(
            &self.windows,
            &self.selected_handles(),
            &self.screens,
            screen,
            template,
        );
        self.set_batch_preview(result, BatchKind::Template(template), screen);
    }

    fn set_batch_preview(&mut self, result: BatchPlanResult, kind: BatchKind, screen: usize) {
        match result {
            BatchPlanResult::Planned(windows) if windows.is_empty() => {
                self.multi_select.preview = None;
                self.status = batch_plan_error(&self, &BatchPlanError::TooFewWindows);
            }
            BatchPlanResult::Planned(windows) => {
                self.multi_select.preview = Some(BatchPreview {
                    kind,
                    screen,
                    windows,
                    unresolved: Vec::new(),
                });
                self.status = self.tr("batch_preview_ready").into();
            }
            BatchPlanResult::Failed(error) => {
                self.multi_select.preview = None;
                self.status = batch_plan_error(self, &error);
            }
        }
    }

    /// Save the normal windows as a layout. Saving only records geometry for
    /// this session and never creates an executable preview.
    pub(super) fn save_layout_preview(&mut self) {
        self.menu.cancel();
        let snapshot = LayoutSnapshot::from_windows(&self.windows);
        if snapshot.windows.is_empty() {
            self.status = self.tr("layout_save_empty").into();
            return;
        }
        let count = snapshot.windows.len();
        self.multi_select.layout_snapshot = Some(snapshot);
        self.multi_select.preview = None;
        self.status = self
            .tr("layout_saved_preview")
            .replace("{count}", &count.to_string());
    }

    /// Build a restore preview. Each saved window is matched to a live window;
    /// ambiguous or missing matches are listed for the user and are not moved.
    pub(super) fn preview_layout_restore(&mut self) {
        self.menu.cancel();
        let Some(snapshot) = self.multi_select.layout_snapshot.clone() else {
            self.status = self.tr("layout_restore_missing").into();
            return;
        };
        let items = crate::batch::plan_restore(&snapshot, &self.windows);
        let mut windows = Vec::new();
        let mut unresolved = Vec::new();
        for item in items {
            match item.matched {
                Some(hwnd) => {
                    let Some(win) = self.windows.iter().find(|win| win.hwnd == hwnd) else {
                        unresolved.push(item);
                        continue;
                    };
                    windows.push(PlannedWindow {
                        target: win.target(),
                        title: item.saved.title.clone(),
                        screen: item.saved.screen,
                        rect: item.saved.rect,
                    })
                }
                None => unresolved.push(item),
            }
        }
        if windows.is_empty() {
            self.multi_select.preview = None;
            self.status = self.tr("layout_restore_unmatched").into();
            return;
        }
        self.status = self.tr("batch_preview_ready").into();
        self.multi_select.preview = Some(BatchPreview {
            kind: BatchKind::Restore,
            screen: 0,
            windows,
            unresolved,
        });
    }

    /// The user confirms which candidate belongs to one unresolved saved window.
    pub(super) fn resolve_restore_match(&mut self, saved_hwnd: usize, candidate: usize) {
        let Some(preview) = self.multi_select.preview.as_mut() else {
            return;
        };
        let Some(index) = preview
            .unresolved
            .iter()
            .position(|item| item.saved.hwnd == saved_hwnd)
        else {
            return;
        };
        if !preview.unresolved[index].ambiguous.contains(&candidate) {
            return;
        }
        let Some(win) = self.windows.iter().find(|win| win.hwnd == candidate) else {
            return;
        };
        let item = preview.unresolved.remove(index);
        preview.windows.push(PlannedWindow {
            target: win.target(),
            title: item.saved.title.clone(),
            screen: item.saved.screen,
            rect: item.saved.rect,
        });
    }

    /// Execute the confirmed preview. Every window is captured before the first
    /// move so a single Ctrl+Z restores the whole batch.
    pub(super) fn confirm_batch(&mut self) -> iced::Task<Message> {
        let Some(preview) = self.multi_select.preview.clone() else {
            return iced::Task::none();
        };
        let moves: Vec<BatchMove> = preview
            .windows
            .iter()
            .map(|item| BatchMove {
                target: item.target,
                rect: item.rect,
            })
            .collect();
        self.multi_select.preview = None;
        match crate::win32::execute_batch(&moves) {
            Ok(execution) => {
                self.last_move = Some(execution.undo);
                let failed_index = execution.failure.as_ref().and_then(|failure| {
                    preview
                        .windows
                        .iter()
                        .position(|item| item.target.hwnd == failure.hwnd)
                });
                let moved = failed_index.unwrap_or(preview.windows.len());
                if let Some(failure) = execution.failure {
                    self.status = batch_failure_status(
                        self,
                        failed_index
                            .and_then(|index| preview.windows.get(index))
                            .map(|win| win.title.as_str()),
                        &failure,
                        preview.windows.len() - moved - 1,
                    );
                } else {
                    self.status = self
                        .tr(batch_done_key(&preview.kind))
                        .replace("{count}", &moved.to_string());
                }
                let mut task = iced::Task::none();
                for item in &preview.windows {
                    let placement = crate::win32::window_placement(item.target.hwnd)
                        .filter(|_| crate::win32::is_current(item.target));
                    task = iced::Task::batch([task, self.sync_window(item.target.hwnd, placement)]);
                }
                task
            }
            Err(error) => {
                // Nothing moved: capture or identity failed before the first SetWindowPos.
                self.status = self
                    .tr("batch_cancelled")
                    .replace("{error}", &error.to_string());
                iced::Task::none()
            }
        }
    }
}

fn batch_done_key(kind: &BatchKind) -> &'static str {
    match kind {
        BatchKind::Move => "batch_move_done",
        BatchKind::Template(_) => "batch_template_done",
        BatchKind::Restore => "layout_restore_done",
    }
}

fn batch_plan_error(app: &App, error: &BatchPlanError) -> String {
    match error {
        BatchPlanError::TooFewWindows => app.tr("batch_need_more").into(),
        BatchPlanError::TooManyWindows => app
            .tr("batch_too_many")
            .replace("{max}", &crate::batch::MAX_BATCH_WINDOWS.to_string()),
        BatchPlanError::InvalidScreen => app.tr("batch_screen_invalid").into(),
        BatchPlanError::MissingWindows(handles) => app
            .tr("batch_window_unusable")
            .replace("{count}", &handles.len().to_string()),
    }
}

fn batch_failure_status(
    app: &App,
    title: Option<&str>,
    failure: &BatchFailure,
    skipped: usize,
) -> String {
    let reason = match failure.kind {
        crate::batch::BatchFailureKind::InvalidWindow => app.tr("batch_item_invalid"),
        crate::batch::BatchFailureKind::Failed => app.tr("batch_item_failed"),
    };
    app.tr("batch_failed_item")
        .replace("{title}", title.unwrap_or("?"))
        .replace("{reason}", reason)
        .replace("{error}", &failure.message)
        .replace("{skipped}", &skipped.to_string())
}
