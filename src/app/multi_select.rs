use super::{shortcuts, App, Message};
use crate::batch::{
    plan_batch_moves, plan_batch_templates, planned_template_window, BatchFailure, BatchPlanError,
    BatchPlanResult, LayoutSnapshot, MultiSelect, PlannedWindow, RangeSelection, RestoreItem,
};
use crate::templates::{LayoutTemplate, TemplatePlan, TemplateSkipped};
use crate::win32::{self, BatchMove};

/// Multi-selection plus the one pending batch preview.
#[derive(Clone, Debug, Default)]
pub(super) struct BatchState {
    pub(super) selected: MultiSelect,
    pub(super) range: RangeSelection,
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

#[derive(Clone, Debug, PartialEq)]
pub(super) struct BatchPreview {
    pub(super) kind: BatchKind,
    pub(super) screen: usize,
    pub(super) windows: Vec<PlannedWindow>,
    /// Saved windows that could not be matched or need the user's choice.
    pub(super) unresolved: Vec<RestoreItem>,
    /// Selected windows a single-window template will not touch.
    pub(super) skipped: Vec<TemplateSkipped>,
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

    fn visible_rows(&self) -> Vec<usize> {
        self.window_groups()
            .into_iter()
            .flat_map(|(_, windows)| windows)
            .map(|win| win.hwnd)
            .collect()
    }

    fn sync_range_from_selection(&mut self) {
        self.multi_select.range.selected = self.multi_select.selected.clone();
    }

    pub(super) fn range_anchor(&self) -> Option<usize> {
        self.multi_select.range.valid_anchor(&self.visible_rows())
    }

    pub(super) fn select_with_modifiers(
        &mut self,
        hwnd: usize,
        shift: bool,
        control: bool,
    ) -> iced::Task<Message> {
        self.menu.cancel();
        self.multi_select.preview = None;
        self.arrange_preview = None;
        let rows = self.visible_rows();
        if !rows.contains(&hwnd) {
            return iced::Task::none();
        }
        self.sync_range_from_selection();
        if !shift {
            self.multi_select.range.reset(hwnd, control);
            self.multi_select.selected = self.multi_select.range.selected.clone();
            self.selected = if self.multi_select.selected.is_selected(hwnd) {
                Some(hwnd)
            } else {
                self.multi_select.selected.handles().next()
            };
            self.status.clear();
            return iced::Task::none();
        }
        let anchor = self
            .range_anchor()
            .or_else(|| self.selected.filter(|handle| rows.contains(handle)))
            .or_else(|| {
                rows.iter()
                    .copied()
                    .find(|handle| self.multi_select.selected.is_selected(*handle))
            })
            .unwrap_or(hwnd);
        self.multi_select
            .range
            .set_range(&rows, anchor, hwnd, control);
        self.multi_select.selected = self.multi_select.range.selected.clone();
        self.selected = Some(hwnd);
        self.status.clear();
        iced::Task::none()
    }

    pub(super) fn extend_selection(&mut self, down: bool, additive: bool) -> iced::Task<Message> {
        let rows = self.visible_rows();
        if rows.is_empty() {
            return iced::Task::none();
        }
        self.menu.cancel();
        self.multi_select.preview = None;
        self.arrange_preview = None;
        self.sync_range_from_selection();
        self.multi_select.range.drop_stale(&self.windows);
        self.multi_select.selected = self.multi_select.range.selected.clone();
        let prior_anchor = self.range_anchor();
        let fallback_anchor = self
            .selected
            .filter(|handle| rows.contains(handle))
            .or_else(|| {
                rows.iter()
                    .copied()
                    .find(|handle| self.multi_select.selected.is_selected(*handle))
            })
            .or_else(|| {
                self.multi_select
                    .range
                    .endpoint
                    .filter(|handle| rows.contains(handle))
            });
        let target = if let Some(anchor) = prior_anchor.or(fallback_anchor) {
            if prior_anchor.is_none() {
                self.multi_select.range.anchor = Some(anchor);
                self.multi_select.range.endpoint = Some(anchor);
            }
            let Some(target) = self.multi_select.range.extend(&rows, down, additive) else {
                return iced::Task::none();
            };
            target
        } else {
            let fallback = if down { rows[0] } else { rows[rows.len() - 1] };
            self.multi_select.range.reset(fallback, false);
            self.multi_select.selected = self.multi_select.range.selected.clone();
            self.selected = Some(fallback);
            self.status.clear();
            return shortcuts::Reveal::new(fallback).into_task();
        };
        self.multi_select.selected = self.multi_select.range.selected.clone();
        self.selected = Some(target);
        self.status.clear();
        shortcuts::Reveal::new(target).into_task()
    }
    /// A plain click selects one window; Ctrl+click toggles one window.
    /// A pending preview is cancelled by either kind of click.
    pub(super) fn select_window(&mut self, hwnd: usize, extended: bool) {
        self.menu.cancel();
        self.multi_select.preview = None;
        self.arrange_preview = None;
        self.sync_range_from_selection();
        self.multi_select.range.reset(hwnd, extended);
        self.multi_select.selected = self.multi_select.range.selected.clone();
        self.selected = if self.multi_select.selected.is_selected(hwnd) {
            Some(hwnd)
        } else {
            self.multi_select.selected.handles().next()
        };
        self.status.clear();
    }

    /// Drop handles whose windows disappeared; keep the rest across refreshes.
    pub(super) fn refresh_multi_select(&mut self) {
        self.multi_select.range.drop_stale(&self.windows);
        self.multi_select.selected = self.multi_select.range.selected.clone();
        if self.multi_select.selected.is_empty() {
            self.multi_select.preview = None;
        }
    }

    pub(super) fn cancel_batch(&mut self) {
        if self.multi_select.preview.take().is_some() {
            self.status.clear();
        }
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
        self.cancel_arrange();
        if self.multi_select.selected.count() < 2 {
            self.multi_select.preview = None;
            self.status = batch_plan_error(self, &BatchPlanError::TooFewWindows);
            return;
        }
        let result = plan_batch_templates(
            &self.windows,
            &self.selected_handles(),
            &self.screens,
            template,
            win32::arrange_size,
        );
        self.set_template_preview(result);
    }

    /// A maximized window is only placed after an explicit confirmation.
    pub(super) fn preview_single_template(&mut self, hwnd: usize, template: LayoutTemplate) {
        self.menu.cancel();
        self.cancel_arrange();
        let result = plan_batch_templates(
            &self.windows,
            &[hwnd],
            &self.screens,
            template,
            win32::arrange_size,
        );
        self.set_template_preview(result);
    }

    fn set_template_preview(&mut self, result: Result<TemplatePlan, BatchPlanError>) {
        match result {
            Ok(plan) => {
                let empty = plan.items.is_empty();
                self.multi_select.preview = Some(BatchPreview {
                    kind: BatchKind::Template(plan.template),
                    screen: 0,
                    windows: plan.items.iter().map(planned_template_window).collect(),
                    unresolved: Vec::new(),
                    skipped: plan.skipped,
                });
                self.status = self
                    .tr(if empty {
                        "template_preview_empty"
                    } else {
                        "batch_preview_ready"
                    })
                    .into();
            }
            Err(error) => {
                self.multi_select.preview = None;
                self.status = batch_plan_error(self, &error);
            }
        }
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
                    skipped: Vec::new(),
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
                        arrangement: None,
                        restores_maximized: false,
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
            skipped: Vec::new(),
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
            arrangement: None,
            restores_maximized: false,
        });
    }

    /// Execute the confirmed preview. Every window is captured before the first
    /// move so a single Ctrl+Z restores the whole batch.
    pub(super) fn confirm_batch(&mut self) -> iced::Task<Message> {
        let Some(preview) = self.multi_select.preview.clone() else {
            return iced::Task::none();
        };
        if preview.windows.is_empty() {
            return iced::Task::none();
        }
        let moves: Vec<BatchMove> = preview
            .windows
            .iter()
            .map(|item| BatchMove {
                target: item.target,
                rect: item.rect,
                template: match preview.kind {
                    BatchKind::Template(template) => Some(template),
                    _ => None,
                },
                screen: item.screen,
                arrangement: match preview.kind {
                    BatchKind::Template(_) => item.arrangement,
                    _ => None,
                },
            })
            .collect();
        self.multi_select.preview = None;
        match crate::win32::execute_batch(&moves, &self.screens, &self.windows, &self.ignore_rules)
        {
            Ok(execution) => {
                if !execution.undo.entries.is_empty() {
                    self.last_move = Some(execution.undo);
                }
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
                self.sync_z_order();
                task
            }
            Err(error) => {
                // Nothing moved: capture or identity failed before the first SetWindowPos.
                self.status = self.failure("batch_cancelled", &error);
                iced::Task::none()
            }
        }
    }

    pub(super) fn on_query_changed(&mut self) {
        let rows = self.visible_rows();
        let anchor_visible = self
            .multi_select
            .range
            .anchor
            .is_some_and(|anchor| rows.contains(&anchor));
        let endpoint_visible = self
            .multi_select
            .range
            .endpoint
            .is_some_and(|endpoint| rows.contains(&endpoint));
        if !anchor_visible {
            self.multi_select.range.anchor = None;
        }
        if !endpoint_visible {
            self.multi_select.range.endpoint = None;
        }
        if !anchor_visible || !endpoint_visible {
            self.multi_select.range.additive = false;
            self.multi_select.range.base = MultiSelect::default();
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

pub(super) fn batch_failure_status(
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
        .replace("{reason}", reason)
        .replace("{skipped}", &skipped.to_string())
        .replace(
            "{error}",
            &crate::i18n::errors::describe(app.language, &failure.error),
        )
        .replace("{title}", title.unwrap_or("?"))
}
