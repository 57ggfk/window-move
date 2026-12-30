use super::{App, Message};
use crate::hidden::{HiddenId, HiddenWindow, IdentityError, RestoreFailure, Visibility};
use crate::model::WindowTarget;
use crate::win32;
use iced::Task;

#[derive(Debug)]
pub(super) enum LedgerError {
    Load(std::io::Error),
    Save(std::io::Error),
}

impl App {
    pub(super) fn hidden_error_message(&self) -> Option<String> {
        self.hidden_error.as_ref().map(|error| match error {
            LedgerError::Load(error) => self.failure("hidden_load_failed", error),
            LedgerError::Save(error) => self.failure("hidden_save_failed", error),
        })
    }

    pub(super) fn sync_hidden_tray(&self) {
        win32::tray::set_hidden_windows(
            self.hidden.pending().cloned().collect(),
            self.privacy_mode,
            self.hidden_error.is_some(),
        );
    }

    fn sync_hidden_state(&mut self) {
        self.hidden_selected
            .retain(|hwnd| self.hidden.get(*hwnd).is_some_and(HiddenWindow::active));
        self.last_hidden
            .retain(|id| self.hidden.current(*id).is_some());
        self.sync_hidden_tray();
    }

    fn save_hidden(&mut self) {
        self.hidden_error = self.hidden.save().err().map(LedgerError::Save);
        self.sync_hidden_state();
    }

    pub(super) fn start_hidden_session(&mut self) {
        // A temporarily locked file must never be replaced with an empty session.
        match crate::hidden::HiddenStore::load() {
            Ok(store) => self.hidden = store,
            Err(error) => {
                self.hidden_error = Some(LedgerError::Load(error));
                self.sync_hidden_tray();
                return;
            }
        }
        self.check_hidden_windows(false);
        self.hidden_panel = self.hidden.begin_session();
        self.save_hidden();
        if self.hidden_panel {
            let notice = self
                .tr("hidden_crash_notice")
                .replace("{count}", &self.hidden.active_count().to_string());
            if self.status.is_empty() {
                self.status = notice;
            } else {
                self.status = format!("{notice} · {}", self.status);
            }
        }
    }

    /// Native notifications are hints. Re-read the current generations on the UI thread.
    pub(super) fn reconcile_hidden(&mut self) {
        if matches!(self.hidden_error, Some(LedgerError::Load(_))) {
            self.start_hidden_session();
            return;
        }
        if self.hidden.is_empty() && self.hidden_error.is_none() {
            return;
        }
        if self.check_hidden_windows(true) || self.hidden_error.is_some() {
            self.save_hidden();
        }
    }

    fn check_hidden_windows(&mut self, announce_external: bool) -> bool {
        let observations: Vec<_> = self
            .hidden
            .pending()
            .map(|entry| (entry.id(), win32::hidden::probe_hidden(entry)))
            .collect();
        let mut changed = false;
        let mut reasons = Vec::new();
        for (id, result) in observations {
            if !self.hidden.observe(id, result.clone()) {
                continue;
            }
            changed = true;
            let reason = match result {
                Ok(Visibility::Visible) if announce_external => self.tr("hidden_external"),
                Ok(_) => continue,
                Err(reason) => self.hidden_failure_reason(&reason),
            };
            if !reasons.contains(&reason) {
                reasons.push(reason);
            }
        }
        if !reasons.is_empty() {
            self.status = reasons.join(" · ");
        } else if changed && self.status == self.tr("hide_item_unreadable") {
            self.status.clear();
        }
        changed
    }

    pub(super) fn hide_targets(&mut self, targets: &[WindowTarget]) -> std::io::Result<()> {
        self.reconcile_hidden();
        if let Some(message) = self.hidden_error_message() {
            return Err(std::io::Error::other(message));
        }
        let screens = win32::enumerate_screens()?;
        let mut hidden = Vec::new();
        let mut errors = Vec::new();
        for &target in targets {
            match self.hidden.already_hidden(target) {
                Ok(true) => continue,
                Err(failure) => {
                    errors.push(self.hidden_failure_reason(&failure).to_owned());
                    continue;
                }
                Ok(false) => {}
            }
            if let Err(error) = self.hidden.check_insert(target.hwnd) {
                errors.push(error.to_string());
                continue;
            }
            let entry = match win32::hide_window(target.hwnd, &screens, Some(target)) {
                Ok(entry) => entry,
                Err(error) => {
                    errors.push(error.to_string());
                    continue;
                }
            };
            // The UI owns the store exclusively between preflight and insertion.
            self.hidden
                .insert(entry.clone())
                .map_err(|error| std::io::Error::other(error.to_string()))?;
            if let Err(error) = self.hidden.save() {
                errors.push(self.failure("save_failed", &error));
                if win32::restore_hidden(&entry, &screens, None, false).is_ok() {
                    self.hidden.remove(entry.hwnd);
                } else {
                    // Keep the rescue record if rollback failed, including on the next retry.
                    self.check_hidden_windows(false);
                    self.save_hidden();
                }
                continue;
            }
            self.hidden_error = None;
            hidden.push(entry.id());
        }
        if hidden.is_empty() && errors.is_empty() {
            return Ok(());
        }
        if !self.hidden() {
            self.refresh();
        }
        self.sync_hidden_state();
        if hidden.is_empty() {
            return Err(std::io::Error::other(errors.join("; ")));
        }
        self.last_hidden = hidden;
        let count = self.last_hidden.len().to_string();
        self.status = if let Some(reason) = errors.first() {
            format!(
                "{} · {reason}",
                self.tr("hide_batch_partial")
                    .replace("{done}", &count)
                    .replace("{failed}", &errors.len().to_string())
            )
        } else if self.last_hidden.len() == 1 {
            self.tr("hidden_with_undo").into()
        } else {
            self.tr("hide_batch_done").replace("{count}", &count)
        };
        Ok(())
    }

    pub(super) fn hide_selected(&mut self) -> Task<Message> {
        let targets: Vec<WindowTarget> = if self.is_batch_selection() {
            self.selected_handles()
                .into_iter()
                .filter_map(|hwnd| {
                    self.windows
                        .iter()
                        .find(|window| window.hwnd == hwnd)
                        .map(|window| window.target())
                })
                .collect()
        } else {
            self.selected_window()
                .map(|window| window.target())
                .into_iter()
                .collect()
        };
        self.menu.cancel();
        if targets.is_empty() {
            self.status = self.tr("no_selection").into();
            return Task::none();
        }
        match self.hide_targets(&targets) {
            Ok(()) => self.capture_previews(),
            Err(error) => {
                self.status = self.failure("hide_failed", &error);
                Task::none()
            }
        }
    }

    fn hidden_failure_reason(&self, failure: &RestoreFailure) -> &'static str {
        match failure {
            RestoreFailure::Gone => self.tr("hide_item_gone"),
            RestoreFailure::Identity(IdentityError::ReusedHandle) => self.tr("hide_item_reused"),
            RestoreFailure::Identity(IdentityError::Changed) => self.tr("hide_item_identity"),
            RestoreFailure::Unreadable => self.tr("hide_item_unreadable"),
            RestoreFailure::Denied(_) => self.tr("hide_item_denied"),
        }
    }

    pub(super) fn hidden_restore(
        &mut self,
        hwnds: &[usize],
        target_screen: Option<usize>,
        activate: bool,
    ) -> Task<Message> {
        self.reconcile_hidden();
        let Ok(screens) = win32::enumerate_screens() else {
            self.status = self.tr("enumeration_failed").replace("{error}", "screens");
            return Task::none();
        };
        let entries: Vec<HiddenWindow> = hwnds
            .iter()
            .filter_map(|hwnd| self.hidden.get(*hwnd).cloned())
            .collect();
        if entries.is_empty() {
            if hwnds.is_empty() {
                self.status = self.tr("hidden_empty").into();
            }
            return Task::none();
        }
        let report = win32::restore_batch(&entries, &screens, target_screen, activate);
        let restored = report.restored.len();
        let failed = report.failed.len();
        let fallback = report.restored.iter().any(|entry| {
            crate::hidden::HiddenStore::fallback_rect(entry, &screens)
                .is_some_and(|(_, _, fallback)| fallback)
        });
        let activated_hwnd = if activate && restored == 1 {
            report.restored.first().map(|entry| entry.hwnd)
        } else {
            None
        };
        self.hidden.record_outcome(&report);
        self.save_hidden();
        if failed > 0 {
            // A failed postcondition can still leave the target visible.
            self.reconcile_hidden();
        }
        if !self.hidden() {
            self.refresh();
        }
        self.status = if failed == 0 && restored == 0 {
            self.tr("hidden_external").into()
        } else if failed == 0 {
            let mut status = if fallback {
                self.tr("hidden_fallback_notice").to_string()
            } else {
                self.tr("hidden_restore_done").to_string()
            };
            if activated_hwnd.is_some_and(|hwnd| !win32::is_foreground(hwnd)) {
                status.push_str(" · ");
                status.push_str(self.tr("activation_failed"));
            }
            status
        } else {
            let reason = self.hidden_failure_reason(&report.failed[0].1);
            format!(
                "{} · {reason}",
                self.tr("hidden_cleared")
                    .replace("{count}", &restored.to_string())
                    .replace("{failed}", &failed.to_string())
            )
        };
        let previews = self.capture_previews();
        if restored == 0
            || self.hidden()
            || matches!(
                self.preview_source(),
                super::preview::Source::Hidden | super::preview::Source::Icon
            )
        {
            return previews;
        }
        // A window can be visible before DWM has presented its client area.
        // Wait once per batch on the preview worker, keeping request cancellation intact.
        Task::future(async { win32::hidden::wait_for_restored_frame() })
            .discard()
            .chain(previews)
    }

    pub(super) fn restore_hidden_ids(
        &mut self,
        ids: &[HiddenId],
        target_screen: Option<usize>,
        activate: bool,
    ) -> Task<Message> {
        let targets: Vec<_> = ids
            .iter()
            .filter(|id| self.hidden.current(**id).is_some())
            .map(|id| id.hwnd)
            .collect();
        if targets.is_empty() {
            self.reconcile_hidden();
            return Task::none();
        }
        self.hidden_restore(&targets, target_screen, activate)
    }

    pub(super) fn undo_hidden(&mut self) -> Task<Message> {
        self.restore_hidden_ids(&self.last_hidden.clone(), None, false)
    }

    pub(super) fn restore_hidden_on_exit(&mut self) {
        self.reconcile_hidden();
        if matches!(self.hidden_error, Some(LedgerError::Load(_))) {
            return;
        }
        if self.hidden.active_count() > 0 {
            if let Ok(screens) = win32::enumerate_screens() {
                let report = win32::restore_batch(&self.hidden.list(), &screens, None, false);
                self.hidden.record_outcome(&report);
                if !report.failed.is_empty() {
                    self.check_hidden_windows(false);
                }
            }
        }
        self.hidden.finish_session();
        self.save_hidden();
        if self.hidden_error.is_some() {
            self.save_hidden();
        }
    }

    pub(super) fn request_exit(&mut self) -> Task<Message> {
        if self.exiting {
            return Task::none();
        }
        self.restore_hidden_on_exit();
        if let Some(message) = self.hidden_error_message() {
            eprintln!("{message}");
        }
        self.exiting = true;
        iced::exit()
    }

    pub(super) fn hidden_entries(&self) -> Vec<HiddenWindow> {
        self.hidden.list()
    }

    pub(super) fn hidden_title(&self, entry: &HiddenWindow) -> String {
        entry.display_title(self.privacy_mode)
    }

    pub(super) fn hidden_selected_count(&self) -> usize {
        self.hidden_selected.len()
    }

    pub(super) fn hidden_is_selected(&self, hwnd: usize) -> bool {
        self.hidden_selected.contains(&hwnd)
    }

    pub(super) fn toggle_hidden_selection(&mut self, hwnd: usize, extended: bool) {
        if !self.hidden.get(hwnd).is_some_and(HiddenWindow::active) {
            return;
        }
        if !extended {
            self.hidden_selected.clear();
            self.hidden_selected.insert(hwnd);
            return;
        }
        if !self.hidden_selected.insert(hwnd) {
            self.hidden_selected.remove(&hwnd);
        }
    }

    pub(super) fn hidden_selected_targets(&self) -> Vec<usize> {
        self.hidden_selected
            .iter()
            .copied()
            .filter(|hwnd| self.hidden.get(*hwnd).is_some_and(HiddenWindow::active))
            .collect()
    }

    pub(super) fn hidden_has_undo(&self) -> bool {
        self.last_hidden
            .iter()
            .any(|id| self.hidden.current(*id).is_some_and(HiddenWindow::active))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hidden::{HiddenPlacement, HiddenWindow};
    use crate::model::{Rect, WindowState};

    fn entry(hwnd: usize) -> HiddenWindow {
        HiddenWindow::from_capture(
            hwnd,
            100,
            format!("Fixture {hwnd}"),
            "fixture.exe".into(),
            0,
            1,
            Rect::default(),
            HiddenPlacement::default(),
            WindowState::Normal,
            false,
        )
    }

    #[test]
    fn hidden_selection_supports_plain_and_extended_clicks() {
        let mut app = App::default();
        app.hidden.insert(entry(11)).unwrap();
        app.hidden.insert(entry(22)).unwrap();
        assert!(app.hidden_selected_targets().is_empty());
        app.toggle_hidden_selection(11, false);
        assert_eq!(app.hidden_selected_targets(), [11]);
        app.toggle_hidden_selection(22, true);
        assert_eq!(app.hidden_selected_targets(), [11, 22]);
        app.toggle_hidden_selection(11, true);
        assert_eq!(app.hidden_selected_targets(), [22]);
        app.hidden.remove(22);
        assert!(app.hidden_selected_targets().is_empty());
    }
}
