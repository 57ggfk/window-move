use super::multi_select::batch_failure_status;
use super::{App, Message};
use crate::model::{Rect, WindowInfo};
use crate::templates::{
    plan_arrangement, ArrangeError, ArrangeMode, ArrangePlan, ArrangeSkipped, LayoutTemplate,
};
use crate::win32::BatchMove;
use iced::Task;

#[derive(Clone, Debug, PartialEq)]
pub(super) struct ArrangePreview {
    pub(super) mode: ArrangeMode,
    pub(super) template: LayoutTemplate,
    pub(super) screen: usize,
    pub(super) participants: Vec<WindowInfo>,
    pub(super) skipped: Vec<ArrangeSkipped>,
    pub(super) rects: Vec<Rect>,
}

impl App {
    pub(super) fn preview_arrange_current(&mut self, template: LayoutTemplate) {
        self.menu.cancel();
        self.template_menu.cancel();
        self.multi_select.preview = None;
        let target = self
            .selected
            .or_else(|| self.selected_handles().first().copied());
        let selected = self.selected_handles();
        match plan_arrangement(
            &self.windows,
            &self.screens,
            ArrangeMode::CurrentScreen,
            template,
            target,
            &selected,
            None,
        ) {
            Ok(plan) => self.set_arrange_preview(plan),
            Err(error) => {
                self.arrange_preview = None;
                self.status = arrange_error(self, &error);
            }
        }
    }

    pub(super) fn preview_arrange_selected(&mut self, template: LayoutTemplate) {
        self.menu.cancel();
        self.template_menu.cancel();
        self.multi_select.preview = None;
        let selected = self.selected_handles();
        let target = self.selected.or_else(|| selected.first().copied());
        match plan_arrangement(
            &self.windows,
            &self.screens,
            ArrangeMode::Selected,
            template,
            target,
            &selected,
            None,
        ) {
            Ok(plan) => self.set_arrange_preview(plan),
            Err(error) => {
                self.arrange_preview = None;
                self.status = arrange_error(self, &error);
            }
        }
    }

    pub(super) fn set_arrange_screen(&mut self, screen: usize) {
        let Some(preview) = self.arrange_preview.as_ref() else {
            return;
        };
        if preview.mode != ArrangeMode::Selected {
            return;
        }
        let template = preview.template;
        let selected = self.selected_handles();
        let target = self.selected.or_else(|| selected.first().copied());
        match plan_arrangement(
            &self.windows,
            &self.screens,
            ArrangeMode::Selected,
            template,
            target,
            &selected,
            Some(screen),
        ) {
            Ok(plan) => self.set_arrange_preview(plan),
            Err(error) => {
                self.arrange_preview = None;
                self.status = arrange_error(self, &error);
            }
        }
    }

    pub(super) fn cancel_arrange(&mut self) {
        if self.arrange_preview.take().is_some() {
            self.status.clear();
        }
    }

    pub(super) fn confirm_arrange(&mut self) -> Task<Message> {
        let Some(preview) = self.arrange_preview.clone() else {
            return Task::none();
        };
        let selected = self.selected_handles();
        let target = self.selected.or_else(|| selected.first().copied());
        let target_screen = (preview.mode == ArrangeMode::Selected).then_some(preview.screen);
        let fresh = match plan_arrangement(
            &self.windows,
            &self.screens,
            preview.mode,
            preview.template,
            target,
            &selected,
            target_screen,
        ) {
            Ok(plan) => plan,
            Err(_) => {
                self.arrange_preview = None;
                self.status = self.tr("arrange_preview_changed").into();
                return Task::none();
            }
        };
        if !same_plan(&preview, &fresh) {
            self.arrange_preview = None;
            self.status = self.tr("arrange_preview_changed").into();
            return Task::none();
        }
        let Some(screen) = self.screens.get(fresh.screen_index).cloned() else {
            self.arrange_preview = None;
            self.status = self.tr("batch_screen_invalid").into();
            return Task::none();
        };
        let moves: Vec<BatchMove> = fresh
            .participants
            .iter()
            .zip(&fresh.rects)
            .map(|(win, rect)| BatchMove {
                target: win.target(),
                rect: *rect,
                template: None,
                screen: fresh.screen_index,
                require_normal: true,
                expected_monitor: Some(screen.monitor),
            })
            .collect();
        self.arrange_preview = None;
        match crate::win32::execute_batch(&moves, &self.screens, &self.windows, &self.ignore_rules)
        {
            Ok(execution) => {
                if !execution.undo.entries.is_empty() {
                    self.last_move = Some(execution.undo);
                }
                if let Some(failure) = execution.failure {
                    let failed_index = fresh
                        .participants
                        .iter()
                        .position(|win| win.target().hwnd == failure.hwnd);
                    let skipped =
                        failed_index.map_or(0, |index| fresh.participants.len() - index - 1);
                    self.status = batch_failure_status(
                        self,
                        failed_index
                            .and_then(|index| fresh.participants.get(index))
                            .map(|win| win.title.as_str()),
                        &failure,
                        skipped,
                    );
                } else {
                    self.status = self
                        .tr("arrange_done")
                        .replace("{count}", &fresh.participants.len().to_string());
                }
                let mut task = Task::none();
                for win in &fresh.participants {
                    let placement = crate::win32::window_placement(win.hwnd)
                        .filter(|_| crate::win32::is_current(win.target()));
                    task = Task::batch([task, self.sync_window(win.hwnd, placement)]);
                }
                task
            }
            Err(error) => {
                self.status = self.failure("batch_cancelled", &error);
                Task::none()
            }
        }
    }

    fn set_arrange_preview(&mut self, plan: ArrangePlan) {
        self.multi_select.preview = None;
        self.arrange_preview = Some(ArrangePreview {
            mode: plan.mode,
            template: plan.template,
            screen: plan.screen_index,
            participants: plan.participants,
            skipped: plan.skipped,
            rects: plan.rects,
        });
        self.status = self.tr("arrange_preview_ready").into();
    }
}

fn same_plan(left: &ArrangePreview, right: &ArrangePlan) -> bool {
    left.mode == right.mode
        && left.template == right.template
        && left.screen == right.screen_index
        && left.participants == right.participants
        && left.skipped == right.skipped
        && left.rects == right.rects
}

fn arrange_error(app: &App, error: &ArrangeError) -> String {
    match error {
        ArrangeError::InvalidTarget => app.tr("target_stale").into(),
        ArrangeError::InvalidScreen => app.tr("batch_screen_invalid").into(),
        ArrangeError::TooFewWindows => app.tr("arrange_need_more").into(),
        ArrangeError::ScreenTooSmall => app.tr("arrange_too_small").into(),
    }
}
