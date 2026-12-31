use super::multi_select::batch_failure_status;
use super::{App, Message};
use crate::templates::{plan_arrangement, ArrangeError, ArrangeMode, ArrangePlan, LayoutTemplate};
use crate::win32::{self, BatchMove};
use iced::Task;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Choice {
    Maximized,
    Minimized,
}

impl Choice {
    pub(super) const ALL: [Self; 2] = [Self::Maximized, Self::Minimized];

    pub(super) fn id(self) -> &'static str {
        match self {
            Self::Maximized => "maximized",
            Self::Minimized => "minimized",
        }
    }

    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Maximized => "arrange_include_maximized",
            Self::Minimized => "arrange_include_minimized",
        }
    }

    pub(super) fn checked(self, preview: &ArrangePlan) -> bool {
        match self {
            Self::Maximized => preview.options.maximized,
            Self::Minimized => preview.options.minimized,
        }
    }
}

impl App {
    pub(super) fn visible_arrangement(&self) -> Option<&ArrangePlan> {
        self.arrange_preview
            .as_ref()
            .filter(|_| self.settings.is_none() && !self.hidden_panel && !self.offscreen_panel)
    }

    fn arrangement_plan(
        &self,
        mode: ArrangeMode,
        template: LayoutTemplate,
        screen: Option<usize>,
    ) -> Result<ArrangePlan, ArrangeError> {
        let selected = self.selected_handles();
        let target = self.selected.or_else(|| selected.first().copied());
        let order = (template == LayoutTemplate::Cascade)
            .then(|| win32::window_z_order(&self.windows))
            .flatten();
        plan_arrangement(
            &self.windows,
            &self.screens,
            mode,
            template,
            target,
            &selected,
            screen,
            self.arrange_options,
            order.as_deref().unwrap_or(&self.z_order),
            win32::arrange_size,
        )
    }

    pub(super) fn preview_arrange_current(&mut self, template: LayoutTemplate) {
        self.arrange_focus = Some(Choice::Maximized);
        self.preview_arrangement(ArrangeMode::CurrentScreen, template, None);
    }

    pub(super) fn preview_arrange_selected(&mut self, template: LayoutTemplate) {
        self.arrange_focus = Some(Choice::Maximized);
        self.preview_arrangement(ArrangeMode::Selected, template, None);
    }

    pub(super) fn toggle_arrange(&mut self, choice: Choice) {
        let Some(preview) = self.visible_arrangement() else {
            return;
        };
        let (mode, template, screen) = (preview.mode, preview.template, preview.screen);
        let mut settings = crate::settings::load();
        settings.arrange = preview.options;
        match choice {
            Choice::Maximized => settings.arrange.maximized = !settings.arrange.maximized,
            Choice::Minimized => settings.arrange.minimized = !settings.arrange.minimized,
        }
        if let Err(error) = crate::settings::save(&settings) {
            self.status = self.failure("save_failed", &error);
            return;
        }
        self.arrange_options = settings.arrange;
        self.arrange_focus = Some(choice);
        self.preview_arrangement(mode, template, Some(screen));
    }

    pub(super) fn set_arrange_screen(&mut self, screen: usize) {
        if let Some(preview) = self.visible_arrangement() {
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
        self.multi_select.preview = None;
        match self.arrangement_plan(mode, template, screen) {
            Ok(plan) => {
                self.status = plan.blocked.map_or_else(
                    || self.tr("arrange_preview_ready").into(),
                    |error| arrange_error(self, &error),
                );
                self.arrange_preview = Some(plan);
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
        if self
            .visible_arrangement()
            .is_none_or(|plan| plan.blocked.is_some())
        {
            return Task::none();
        }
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
            .zip(&fresh.sizes)
            .map(|((win, rect), size)| BatchMove {
                target: win.target(),
                rect: *rect,
                template: Some(fresh.template),
                screen: fresh.screen,
                arrangement: Some(*size),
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
                self.sync_z_order();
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
