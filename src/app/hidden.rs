use super::{App, Message};
use crate::hidden::{HiddenId, HiddenWindow, IdentityError, RestoreFailure, Visibility};
use crate::model::WindowTarget;
use crate::win32;
use iced::keyboard::key::Named;
use iced::widget::image;
use iced::Task;
use std::collections::BTreeSet;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) enum Focus {
    Outside,
    #[default]
    Back,
    Row(HiddenId),
    Selected,
    All,
}

#[derive(Debug)]
pub(super) enum LedgerError {
    Load(std::io::Error),
    Save(std::io::Error),
}

pub(super) fn toggle_row(selected: &mut BTreeSet<HiddenId>, id: HiddenId) {
    if !selected.insert(id) {
        selected.remove(&id);
    }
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
            .retain(|id| self.hidden.current(*id).is_some_and(HiddenWindow::active));
        self.hidden_icons
            .retain(|id, _| self.hidden.current(*id).is_some());
        if self.hidden_panel && !self.hidden_focus_enabled(self.hidden_focus) {
            self.hidden_focus = Focus::Back;
        }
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
        self.check_hidden_windows(false, &[]);
        let recovery = self.hidden.begin_session();
        if recovery {
            self.set_hidden_panel(true);
        }
        self.save_hidden();
        if recovery {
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
        if self.check_hidden_windows(true, &[]) || self.hidden_error.is_some() {
            self.save_hidden();
        }
    }

    fn check_hidden_windows(&mut self, announce_external: bool, except: &[HiddenId]) -> bool {
        let observations: Vec<_> = self
            .hidden
            .pending()
            .filter(|entry| !except.contains(&entry.id()))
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
                if win32::restore_hidden(&entry).is_ok() {
                    self.hidden.remove(entry.hwnd);
                } else {
                    // Keep the rescue record if rollback failed, including on the next retry.
                    self.check_hidden_windows(false, &[]);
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

    fn restore_status(&self, report: &crate::hidden::RestoreReport, activate: bool) -> String {
        let restored = report.restored.len();
        let failed = report.failed.len();
        let mut messages = Vec::new();
        if failed > 0 || restored > 0 {
            messages.push(
                self.tr("hidden_restore_result")
                    .replace("{count}", &restored.to_string())
                    .replace("{failed}", &failed.to_string()),
            );
        }
        if !report.already_visible.is_empty() {
            messages.push(self.tr("hidden_external").into());
        }
        for (_, failure) in &report.failed {
            let reason = self.hidden_failure_reason(failure);
            if !messages.iter().any(|message| message == reason) {
                messages.push(reason.to_owned());
            }
        }
        if activate
            && report
                .restored
                .first()
                .is_some_and(|entry| !win32::is_foreground(entry.hwnd))
        {
            messages.push(self.tr("activation_failed").into());
        }
        messages.join(" · ")
    }

    // The watcher reports a list change after a restore. When minimized to
    // the tray, the next refresh occurs on recall instead. Preserve the report
    // across that refresh only if no later action replaced it.
    pub(super) fn take_restore_notice(&mut self) -> Option<String> {
        self.hidden_restore_notice
            .take()
            .filter(|notice| *notice == self.status)
    }

    pub(super) fn restore_hidden_ids(&mut self, ids: &[HiddenId], activate: bool) -> Task<Message> {
        if ids.is_empty() {
            return Task::none();
        }
        let entries: Vec<_> = ids
            .iter()
            .filter_map(|id| self.hidden.current(*id).cloned())
            .collect();
        if entries.is_empty() {
            self.reconcile_hidden();
            return Task::none();
        }
        // Other records still participate in reconciliation. The requested
        // records are probed by restore_batch so their failures stay in the report.
        self.check_hidden_windows(true, ids);
        let report = win32::restore_batch(&entries, activate);
        let restored = report.restored.len();
        self.hidden.record_outcome(&report);
        self.save_hidden();
        if !self.hidden() {
            self.refresh();
        }
        self.status = self.restore_status(&report, activate);
        self.hidden_restore_notice = Some(self.status.clone());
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
        self.restore_hidden_ids(&self.last_hidden.clone(), false)
    }

    pub(super) fn restore_hidden_on_exit(&mut self) {
        if matches!(self.hidden_error, Some(LedgerError::Load(_))) {
            self.start_hidden_session();
            if matches!(self.hidden_error, Some(LedgerError::Load(_))) {
                return;
            }
        }
        let entries: Vec<_> = self.hidden.pending().cloned().collect();
        let report = win32::restore_batch(&entries, false);
        self.hidden.record_outcome(&report);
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

    pub(super) fn hidden_title(&self, entry: &HiddenWindow) -> String {
        entry.display_title(self.privacy_mode)
    }

    pub(super) fn set_hidden_panel(&mut self, open: bool) {
        self.hidden_panel = open;
        self.hidden_selected.clear();
        self.hidden_focus = Focus::Back;
        if open {
            self.cancel_recording();
            self.hotkey_focus = None;
            self.settings = None;
            self.offscreen_panel = false;
            self.menu.cancel();
            self.template_menu.cancel();
        }
    }

    pub(super) fn hidden_trigger_label(&self) -> String {
        let action = if self.hidden_panel {
            "hidden_close"
        } else {
            "hidden_open"
        };
        format!("{} ({})", self.tr(action), self.hidden.active_count())
    }

    pub(super) fn hidden_selected_count(&self) -> usize {
        self.hidden_selected.len()
    }

    pub(super) fn hidden_selection_label(&self) -> String {
        self.tr("hidden_selected_count")
            .replace("{count}", &self.hidden_selected_count().to_string())
    }

    pub(super) fn toggle_hidden_selection(&mut self, id: HiddenId) {
        if !self.hidden_panel || !self.hidden.current(id).is_some_and(HiddenWindow::active) {
            return;
        }
        self.hidden_focus = Focus::Row(id);
        toggle_row(&mut self.hidden_selected, id);
    }

    #[cfg(test)]
    pub(super) fn hidden_selected_targets(&self) -> Vec<usize> {
        self.hidden_selected.iter().map(|id| id.hwnd).collect()
    }

    fn hidden_focus_enabled(&self, focus: Focus) -> bool {
        match focus {
            Focus::Outside | Focus::Back => true,
            Focus::Row(id) => self.hidden.current(id).is_some_and(HiddenWindow::active),
            Focus::Selected => !self.hidden_selected.is_empty(),
            Focus::All => self.hidden.active_count() > 0,
        }
    }

    pub(super) fn hidden_controls(&self, has_selection: bool) -> Vec<Focus> {
        let mut controls = vec![Focus::Back];
        controls.extend(self.hidden.active().map(|entry| Focus::Row(entry.id())));
        if controls.len() > 1 {
            if has_selection {
                controls.push(Focus::Selected);
            }
            controls.push(Focus::All);
        }
        controls
    }

    pub(super) fn focus_hidden(&mut self, focus: Focus) -> Task<Message> {
        if !self.hidden_panel || !self.hidden_focus_enabled(focus) {
            return Task::none();
        }
        self.hidden_focus = focus;
        match focus {
            Focus::Row(id) => super::shortcuts::Reveal::hidden_row(id.hwnd).into_task(),
            _ => Task::none(),
        }
    }

    pub(super) fn hidden_row_focus(&self, current: Focus, key: Named) -> Focus {
        let rows: Vec<_> = self
            .hidden
            .active()
            .map(|entry| Focus::Row(entry.id()))
            .collect();
        let Some(last) = rows.len().checked_sub(1) else {
            return Focus::Back;
        };
        let index = rows.iter().position(|focus| *focus == current);
        match key {
            Named::Home => rows[0],
            Named::End => rows[last],
            Named::ArrowDown => rows[index.map_or(0, |i| (i + 1).min(last))],
            Named::ArrowUp => rows[index.map_or(last, |i| i.saturating_sub(1))],
            _ => current,
        }
    }

    // Reserve each generation before scheduling. None also caches a failed
    // lookup so opening the panel again cannot repeatedly query a hung app.
    pub(super) fn with_hidden_icons(&mut self, task: Task<Message>) -> Task<Message> {
        if self.hidden() || !self.hidden_panel || self.exiting {
            return task;
        }
        let mut tasks = Vec::new();
        for entry in self.hidden.active() {
            let id = entry.id();
            if let std::collections::btree_map::Entry::Vacant(slot) = self.hidden_icons.entry(id) {
                slot.insert(None);
                tasks.push(Task::perform(
                    async move {
                        let size = win32::ICON_SIZE;
                        win32::window_icon(id.hwnd, size).map(|icon| {
                            image::Handle::from_rgba(icon.width, icon.height, icon.pixels)
                        })
                    },
                    move |icon| Message::HiddenIcon(id, icon),
                ));
            }
        }
        if tasks.is_empty() {
            return task;
        }
        tasks.push(task);
        Task::batch(tasks)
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
    fn hidden_selection_toggles_single_and_multiple_rows_without_modifiers() {
        let mut app = App::default();
        app.hidden.insert(entry(11)).unwrap();
        app.hidden.insert(entry(22)).unwrap();
        assert!(app.hidden_selected_targets().is_empty());
        app.hidden_panel = true;
        let first = app.hidden.get(11).unwrap().id();
        let second = app.hidden.get(22).unwrap().id();
        let _ = app.update(Message::HiddenPress(first));
        assert_eq!(app.hidden_selected_targets(), [11]);
        let _ = app.update(Message::HiddenPress(second));
        assert_eq!(app.hidden_selected_targets(), [11, 22]);
        let _ = app.update(Message::HiddenPress(first));
        assert_eq!(app.hidden_selected_targets(), [22]);
        let _ = app.update(Message::HiddenPress(second));
        assert!(app.hidden_selected_targets().is_empty());
    }

    #[test]
    fn hidden_restore_reports_counts_and_keeps_only_retryable_rows_selected() {
        use crate::hidden::RestoreReport;
        let mut app = App {
            hidden_panel: true,
            ..App::default()
        };
        let restored = entry(11);
        let denied = entry(22);
        let external = entry(33);
        for item in [&restored, &denied, &external] {
            app.hidden.insert(item.clone()).unwrap();
            app.toggle_hidden_selection(item.id());
            app.last_hidden.push(item.id());
        }
        let mut report = RestoreReport {
            restored: vec![restored],
            failed: vec![(denied.clone(), RestoreFailure::Denied("blocked".into()))],
            already_visible: vec![external.id()],
        };
        app.hidden.record_outcome(&report);
        app.sync_hidden_state();
        assert_eq!(app.hidden_selected_targets(), [22]);
        assert_eq!(app.last_hidden, [denied.id()]);
        assert_eq!(app.hidden.list(), [denied]);
        let status = app.restore_status(&report, false);
        assert!(status.contains(
            &app.tr("hidden_restore_result")
                .replace("{count}", "1")
                .replace("{failed}", "1")
        ));
        assert!(status.contains(app.tr("hide_item_denied")));
        assert!(status.contains(app.tr("hidden_external")));
        report.restored.clear();
        report.already_visible.clear();
        assert_eq!(
            app.restore_status(&report, false),
            format!(
                "{} · {}",
                app.tr("hidden_restore_result")
                    .replace("{count}", "0")
                    .replace("{failed}", "1"),
                app.tr("hide_item_denied")
            )
        );
    }

    #[test]
    fn hidden_icons_are_requested_once_per_generation_and_late_results_expire() {
        use iced_runtime::task::into_stream;
        let mut app = App::default();
        let first = entry(11);
        app.hidden.insert(first.clone()).unwrap();
        assert!(into_stream(app.with_hidden_icons(Task::none())).is_none());
        app.hidden_panel = true;
        assert!(into_stream(app.with_hidden_icons(Task::none())).is_some());
        assert_eq!(app.hidden_icons.len(), 1);
        assert!(into_stream(app.with_hidden_icons(Task::none())).is_none());
        let _ = app.update(Message::HiddenIcon(first.id(), None));
        assert!(into_stream(app.with_hidden_icons(Task::none())).is_none());
        app.hidden.remove(first.hwnd);
        let next = entry(first.hwnd);
        app.hidden.insert(next.clone()).unwrap();
        app.sync_hidden_state();
        assert!(into_stream(app.with_hidden_icons(Task::none())).is_some());
        let icon = image::Handle::from_rgba(1, 1, vec![255; 4]);
        let _ = app.update(Message::HiddenIcon(first.id(), Some(icon.clone())));
        assert!(app.hidden_icons[&next.id()].is_none());
        let _ = app.update(Message::HiddenIcon(next.id(), Some(icon)));
        assert!(app.hidden_icons[&next.id()].is_some());
        assert_eq!(app.hidden_icons.len(), 1);
    }
}
