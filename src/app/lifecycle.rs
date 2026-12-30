use super::{App, Message};
use crate::settings::{self, CloseAction};
use iced::widget::{column, text};
use iced::{Element, Task};

#[derive(Default, PartialEq, Eq)]
pub(super) enum ManagerState {
    #[default]
    Starting,
    ClosePending,
    Visible,
    Hidden,
}

impl App {
    pub(super) fn hidden(&self) -> bool {
        self.manager_state == ManagerState::Hidden
    }

    pub(super) fn manager_ready(&mut self, hwnd: usize) -> Task<Message> {
        self.manager_hwnd = hwnd;
        let pending = self.manager_state == ManagerState::ClosePending;
        self.manager_state = ManagerState::Visible;
        crate::win32::observe_manager_close(hwnd);
        if pending {
            return self.close_manager();
        }
        Task::none()
    }

    pub(super) fn close_manager(&mut self) -> Task<Message> {
        if matches!(
            self.manager_state,
            ManagerState::Starting | ManagerState::ClosePending
        ) {
            self.manager_state = ManagerState::ClosePending;
            return Task::none();
        }
        if self.close_action == CloseAction::Exit
            || self.manager_hwnd == 0
            || !crate::win32::tray::ensure_icon()
        {
            return self.request_exit();
        }
        // Re-check visibility after hiding: a tray failure must never leave the
        // manager invisible with no way to recall it.
        if !crate::win32::set_manager_visible(self.manager_hwnd, false) {
            return self.request_exit();
        }
        self.suspend_manager();
        self.tray_unavailable = false;
        if !self.tray_hint_shown && !crate::win32::tray::show_hint(self.tr("tray_hint")) {
            self.tray_unavailable = true;
            let _ = crate::win32::set_manager_visible(self.manager_hwnd, true);
            self.manager_state = ManagerState::Visible;
            return self.request_exit();
        }
        if !self.tray_hint_shown {
            self.tray_hint_shown = true;
            let mut current = settings::load();
            current.tray_hint_shown = true;
            // If the profile is read-only, still suppress repeats in this session.
            let _ = settings::save(&current);
        }
        Task::none()
    }

    pub(super) fn suspend_manager(&mut self) {
        self.cancel_recording();
        self.hotkey_focus = None;
        self.manager_state = ManagerState::Hidden;
        self.previews.clear();
        // Dropping the view also drops the scrollable's widget state.
        self.list_scroll_y = 0.0;
        self.last_click = None;
        self.composing = false;
        self.control_pressed = false;
        self.shift_pressed = false;
        self.menu.cancel();
        self.template_menu.cancel();
        self.cancel_batch();
        self.cancel_arrange();
        drop(self.drag_end());
    }

    pub(super) fn close_actions(&self) -> [(CloseAction, &'static str); 2] {
        [
            (CloseAction::Tray, self.tr("close_tray")),
            (CloseAction::Exit, self.tr("close_exit")),
        ]
    }

    pub(super) fn close_action_choices(&self) -> Element<'_, Message> {
        let mut choices = column![text(self.tr("close_action"))].spacing(6);
        for (action, label) in self.close_actions() {
            choices = choices.push(
                iced_cube::radio(label, action, Some(self.close_action))
                    .on_select(Message::CloseActionSelected),
            );
        }
        choices.into()
    }

    pub(super) fn set_close_action(&mut self, action: CloseAction) {
        self.menu.cancel();
        let mut current = settings::load();
        current.close_action = action;
        current.tray_hint_shown = self.tray_hint_shown;
        if let Err(error) = settings::save(&current) {
            self.status = self
                .tr("close_save_failed")
                .replace("{error}", &error.to_string());
            return;
        }
        self.close_action = action;
        self.status.clear();
    }
}
