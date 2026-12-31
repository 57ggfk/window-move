use super::multi_select::batch_failure_status;
use super::{App, Message};
use crate::templates::{plan_arrangement, ArrangeError, ArrangeMode, ArrangePlan, LayoutTemplate};
use crate::win32::{self, BatchMove};
use iced::Task;

impl App {
    fn arrangement_plan(
        &self,
        mode: ArrangeMode,
        template: LayoutTemplate,
        screen: Option<usize>,
    ) -> Result<ArrangePlan, ArrangeError> {
        let selected = self.selected_handles();
        let target = self.selected.or_else(|| selected.first().copied());
        plan_arrangement(
            &self.windows,
            &self.screens,
            mode,
            template,
            target,
            &selected,
            screen,
            win32::is_resizable,
        )
    }

    pub(super) fn preview_arrange_current(&mut self, template: LayoutTemplate) {
        self.preview_arrangement(ArrangeMode::CurrentScreen, template, None);
    }

    pub(super) fn preview_arrange_selected(&mut self, template: LayoutTemplate) {
        self.preview_arrangement(ArrangeMode::Selected, template, None);
    }

    pub(super) fn set_arrange_screen(&mut self, screen: usize) {
        if let Some(preview) = &self.arrange_preview {
            if preview.mode == ArrangeMode::Selected {
                self.preview_arrangement(preview.mode, preview.template, Some(screen));
            }
        }
    }

    fn preview_arrangement(
        &mut self,
        mode: ArrangeMode,
        template: LayoutTemplate,
        screen: Option<usize>,
    ) {
        self.menu.cancel();
        self.template_menu.cancel();
        self.multi_select.preview = None;
        match self.arrangement_plan(mode, template, screen) {
            Ok(plan) => {
                self.arrange_preview = Some(plan);
                self.status = self.tr("arrange_preview_ready").into();
            }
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
        let Some(preview) = self.arrange_preview.take() else {
            return Task::none();
        };
        let target_screen = (preview.mode == ArrangeMode::Selected).then_some(preview.screen);
        let fresh = match self.arrangement_plan(preview.mode, preview.template, target_screen) {
            Ok(plan) if plan == preview => plan,
            _ => {
                self.status = self.tr("arrange_preview_changed").into();
                return Task::none();
            }
        };
        let moves: Vec<BatchMove> = fresh
            .participants
            .iter()
            .zip(&fresh.rects)
            .map(|(win, rect)| BatchMove {
                target: win.target(),
                rect: *rect,
                template: None,
                screen: fresh.screen,
                require_normal: true,
                expected_monitor: Some(fresh.destination.monitor),
            })
            .collect();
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
}

fn arrange_error(app: &App, error: &ArrangeError) -> String {
    match error {
        ArrangeError::InvalidTarget => app.tr("target_stale").into(),
        ArrangeError::InvalidScreen => app.tr("batch_screen_invalid").into(),
        ArrangeError::TooFewWindows => app.tr("arrange_need_more").into(),
        ArrangeError::ScreenTooSmall => app.tr("arrange_too_small").into(),
    }
}
