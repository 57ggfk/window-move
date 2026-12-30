use super::{App, Message};
use crate::hidden::{HiddenWindow, IdentityError, RestoreFailure, RestoreReport};
use crate::model::WindowTarget;
use crate::win32;
use iced::Task;

impl App {
    pub(super) fn sync_hidden_tray(&mut self) {
        win32::tray::set_hidden_windows(self.hidden.list(), self.privacy_mode);
    }

    fn sync_hidden_after_report(&mut self, report: &RestoreReport) {
        self.hidden.record_outcome(report);
        let _ = self.hidden.save();
        self.sync_hidden_tray();
    }

    /// Hide each target and persist it immediately. A failed save is rolled
    /// back by restoring the just-hidden window, so a crash can never leave a
    /// window hidden without a durable ledger record.
    pub(super) fn hide_targets(&mut self, targets: &[WindowTarget]) -> std::io::Result<()> {
        let screens = win32::enumerate_screens()?;
        let mut hidden = Vec::new();
        let mut errors = Vec::new();
        for &target in targets {
            let entry = match win32::hide_window(target.hwnd, &screens, Some(target)) {
                Ok(entry) => entry,
                Err(error) => {
                    errors.push(error.to_string());
                    continue;
                }
            };
            if let Err(error) = self.hidden.insert(entry.clone()) {
                let _ = win32::restore_hidden(&entry, &screens, None, false);
                errors.push(error.to_string());
                continue;
            }
            if let Err(error) = self.hidden.save() {
                self.hidden.remove(entry.hwnd);
                if win32::restore_hidden(&entry, &screens, None, false).is_err() {
                    let _ = self.hidden.insert(entry.clone());
                    let _ = self.hidden.save();
                }
                errors.push(error.to_string());
                continue;
            }
            hidden.push(entry);
        }
        self.refresh();
        self.sync_hidden_tray();
        self.last_hidden = hidden.clone();
        self.hidden_flash = !hidden.is_empty();
        if errors.is_empty() {
            self.status = if hidden.len() == 1 {
                self.tr("hidden_with_undo").into()
            } else {
                self.tr("hide_batch_done")
                    .replace("{count}", &hidden.len().to_string())
            };
            return Ok(());
        }
        if hidden.is_empty() {
            return Err(std::io::Error::other(errors.join("; ")));
        }
        self.status = self
            .tr("hide_batch_partial")
            .replace("{done}", &hidden.len().to_string())
            .replace("{failed}", &errors.len().to_string());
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
            RestoreFailure::Identity(IdentityError::ReusedHandle | IdentityError::Changed) => {
                self.tr("hide_item_identity")
            }
            RestoreFailure::Denied(_) => self.tr("hide_item_denied"),
        }
    }

    pub(super) fn hidden_restore(
        &mut self,
        hwnds: &[usize],
        target_screen: Option<usize>,
        activate: bool,
    ) -> Task<Message> {
        let Ok(screens) = win32::enumerate_screens() else {
            self.status = self.tr("enumeration_failed").replace("{error}", "screens");
            return Task::none();
        };
        let entries: Vec<HiddenWindow> = hwnds
            .iter()
            .filter_map(|hwnd| self.hidden.get(*hwnd).cloned())
            .collect();
        if entries.is_empty() {
            self.status = self.tr("hidden_empty").into();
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
        self.sync_hidden_after_report(&report);
        self.refresh();
        self.hidden_selected
            .retain(|hwnd| self.hidden.contains(*hwnd));
        self.hidden_flash = false;
        self.last_hidden.clear();
        self.status = if failed == 0 {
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

    pub(super) fn undo_hidden(&mut self) -> Task<Message> {
        if !self.hidden_flash || self.last_hidden.is_empty() {
            return Task::none();
        }
        let hwnds: Vec<usize> = self.last_hidden.iter().map(|entry| entry.hwnd).collect();
        self.hidden_flash = false;
        self.last_hidden.clear();
        self.hidden_restore(&hwnds, None, false)
    }

    pub(super) fn restore_hidden_on_exit(&mut self) {
        let Ok(screens) = win32::enumerate_screens() else {
            if !self.hidden.is_empty() {
                self.hidden.mark_active();
            }
            return;
        };
        let entries = self.hidden.list();
        if entries.is_empty() {
            self.hidden.mark_clean();
            return;
        }
        let report = win32::restore_batch(&entries, &screens, None, false);
        self.sync_hidden_after_report(&report);
        if self.hidden.is_empty() {
            self.hidden.mark_clean();
        } else {
            // Failed records remain active so the next launch offers recovery.
            self.hidden.mark_active();
        }
    }

    pub(super) fn request_exit(&mut self) -> Task<Message> {
        if self.exiting {
            return Task::none();
        }
        self.exiting = true;
        self.restore_hidden_on_exit();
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
            .filter(|hwnd| self.hidden.contains(*hwnd))
            .collect()
    }

    pub(super) fn hidden_has_undo(&self) -> bool {
        self.hidden_flash && !self.last_hidden.is_empty()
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
