use super::{App, Message};
use crate::model::{is_offscreen, Screen, ScreenTarget, WindowAction, WindowState, WindowTarget};
use crate::templates::{LayoutTemplate, UndoBatch};
use crate::win32;
use iced::Task;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Command {
    MoveToScreen(ScreenTarget),
    MoveToCursor,
    RecoverOffscreen,
    Center,
    Action(WindowAction),
    Template(LayoutTemplate),
}

pub(super) const ACTIONS: [(&str, Command); 7] = [
    ("center", Command::Center),
    ("activate", Command::Action(WindowAction::Activate)),
    ("最大化", Command::Action(WindowAction::Maximize)),
    ("最小化", Command::Action(WindowAction::Minimize)),
    ("还原", Command::Action(WindowAction::Restore)),
    ("topmost", Command::Action(WindowAction::ToggleTopmost)),
    ("close", Command::Action(WindowAction::Close)),
];

pub(super) fn action_label(key: &'static str) -> &'static str {
    match key {
        "center" => "居中到当前屏幕",
        "activate" => "激活到前台",
        "topmost" => "置顶/取消置顶",
        "close" => "关闭",
        _ => key,
    }
}

pub(super) fn screen_at_cursor(
    screens: &[Screen],
    (x, y): (i32, i32),
) -> Option<(usize, ScreenTarget)> {
    screens
        .iter()
        .enumerate()
        .find_map(|(index, screen)| screen.rect.contains(x, y).then(|| (index, screen.target())))
}

impl App {
    pub(super) fn run_command(&mut self, target: WindowTarget, command: Command) -> Task<Message> {
        self.menu.cancel();
        if command == Command::RecoverOffscreen && self.offscreen_panel {
            if !self.windows.iter().any(|win| win.target() == target) {
                self.status = self.tr("target_stale").into();
                return Task::none();
            }
            self.select_window(target.hwnd, false);
        }
        if self.selected != Some(target.hwnd) || self.is_batch_selection() {
            return Task::none();
        }
        let Some(win) = self
            .selected_window()
            .filter(|w| w.target() == target && win32::is_managed(w, &self.exclude_rules))
        else {
            self.selected = None;
            self.multi_select.selected.retains_existing(&[]);
            self.status = "目标窗口已失效，请刷新后重新选择".into();
            return Task::none();
        };
        if let Command::Action(action) = command {
            return self.perform_action(win.hwnd, action);
        }
        if let Command::Template(template) = command {
            return self.apply_template(target, template);
        }
        match self.move_selected(target, command) {
            Ok(position) => self.sync_window(target.hwnd, Some(position)),
            Err(error) => {
                self.status = format!("移动失败: {error}");
                Task::none()
            }
        }
    }

    fn move_selected(
        &mut self,
        target: WindowTarget,
        command: Command,
    ) -> std::io::Result<crate::model::WindowPlacement> {
        let screens = win32::enumerate_screens()?;
        let before = win32::capture_position(target, &screens)?;
        if command == Command::RecoverOffscreen {
            let placement = before.placement();
            if placement.state != WindowState::Normal || !is_offscreen(&placement.rect, &screens) {
                return Err(std::io::Error::other("窗口已可见或状态改变，无需找回"));
            }
        }
        let destination = match command {
            Command::MoveToScreen(screen) => Some(screen),
            Command::RecoverOffscreen if screens.len() == 1 => Some(screens[0].target()),
            Command::MoveToCursor | Command::RecoverOffscreen => {
                screen_at_cursor(&screens, win32::cursor_position()?).map(|(_, screen)| screen)
            }
            Command::Center => Some(before.screen()),
            Command::Action(_) | Command::Template(_) => unreachable!(),
        };
        let screen = destination
            .and_then(|screen| screen.index_in(&screens))
            .ok_or_else(|| std::io::Error::other("目标屏幕已断开、发生变化或鼠标不在任何屏幕上"))?;
        if !win32::is_current(target) {
            return Err(std::io::Error::other("目标窗口已失效"));
        }
        if command == Command::RecoverOffscreen {
            let work = screens[screen].work_rect.unwrap_or(screens[screen].rect);
            win32::move_window_with(target.hwnd, &|rect| {
                (
                    work.left + (work.width() - rect.width()).max(0) / 2,
                    work.top + (work.height() - rect.height()).max(0) / 2,
                )
            })?;
        } else {
            win32::move_window_to_screen(target.hwnd, screen, &screens)?;
        }
        let after = win32::window_placement(target.hwnd)
            .filter(|_| win32::is_current(target))
            .ok_or_else(|| std::io::Error::other("无法读取移动后的窗口位置"))?;
        if after.monitor != screens[screen].monitor {
            return Err(std::io::Error::other("窗口没有移到指定屏幕"));
        }
        if before.changed(after) {
            self.last_move = Some(UndoBatch::single(before));
        }
        self.status = self
            .screens
            .iter()
            .position(|known| known.monitor == after.monitor)
            .map_or_else(
                || "窗口已移动，请刷新屏幕列表".into(),
                |index| format!("已移动到屏幕 {}", index + 1),
            );
        if command == Command::RecoverOffscreen
            && win32::is_current(target)
            && win32::apply_window_action(target.hwnd, WindowAction::Activate).is_err()
        {
            self.status.push_str(" · ");
            self.status.push_str(self.tr("activation_failed"));
        }
        Ok(after)
    }

    pub(super) fn undo_move(&mut self) -> Task<Message> {
        if self.drag.is_some() || self.menu.state.is_open() {
            return Task::none();
        }
        let Some(previous) = self.last_move.clone() else {
            return Task::none();
        };
        if previous.entries.iter().any(|(target, _)| {
            if self.exclude_rules.is_empty() {
                return !win32::is_current(*target);
            }
            !self
                .windows
                .iter()
                .any(|win| win.target() == *target && win32::is_managed(win, &self.exclude_rules))
        }) {
            self.last_move = None;
            self.status = "撤销失败: 目标窗口已失效".into();
            return Task::none();
        }
        match win32::enumerate_screens().and_then(|screens| {
            let mut placements = Vec::new();
            for &(_, position) in &previous.entries {
                placements.push((
                    position.target.hwnd,
                    win32::restore_position(position, &screens)?,
                ));
            }
            Ok(placements)
        }) {
            Ok(placements) => {
                self.last_move = None;
                self.status = "已撤销上次移动".into();
                let mut task = Task::none();
                for (hwnd, placement) in placements {
                    task = Task::batch([task, self.sync_window(hwnd, Some(placement))]);
                }
                task
            }
            Err(error) => {
                self.status = format!("撤销失败: {error}");
                Task::none()
            }
        }
    }

    fn apply_template(&mut self, target: WindowTarget, template: LayoutTemplate) -> Task<Message> {
        match win32::apply_template(template, target) {
            Ok((batch, _)) => {
                self.last_move = Some(batch.clone());
                self.status = self
                    .tr("template_applied")
                    .replace("{template}", self.tr(template.label_key()));
                let mut task = Task::none();
                for (win_target, _) in &batch.entries {
                    let placement = win32::window_placement(win_target.hwnd)
                        .filter(|_| win32::is_current(*win_target));
                    task = Task::batch([task, self.sync_window(win_target.hwnd, placement)]);
                }
                task
            }
            Err(error) => {
                self.status = self
                    .tr("template_failed")
                    .replace("{error}", &error.to_string());
                Task::none()
            }
        }
    }

    pub(super) fn activate_card(&mut self, target: WindowTarget) -> Task<Message> {
        let Some(win) = self.selected_window().filter(|win| win.target() == target) else {
            return Task::none();
        };
        let screen = self.screens.get(win.screen).cloned();
        let valid = win32::is_managed(win, &self.exclude_rules);
        let success =
            valid && win32::apply_window_action(target.hwnd, WindowAction::Activate).is_ok();
        let current =
            win32::window_placement(target.hwnd).filter(|_| valid && win32::is_current(target));
        let (task, label) = if let Some(placement) = current {
            let activated = success
                && placement.state != WindowState::Minimized
                && win32::is_foreground(target.hwnd);
            (
                self.sync_window(target.hwnd, Some(placement)),
                if activated {
                    "activated"
                } else {
                    "activation_failed"
                },
            )
        } else {
            (self.update(Message::Refresh), "target_stale")
        };
        self.status = self.tr(label).into();
        if let Some(screen) = screen {
            win32::activation_hint(&screen, &self.status);
        }
        task
    }

    fn perform_action(&mut self, hwnd: usize, action: WindowAction) -> Task<Message> {
        let result = win32::apply_window_action(hwnd, action);
        let placement = win32::window_placement(hwnd);
        // Activation can restore an iconic target even when the OS denies focus.
        let minimized_changed = self.selected_window().is_some_and(|win| {
            (win.state == WindowState::Minimized)
                != placement.is_some_and(|p| p.state == WindowState::Minimized)
        });
        let recapture = result.is_ok()
            && matches!(action, WindowAction::ToggleTopmost | WindowAction::Activate);
        self.status = match result {
            Ok(()) => self.tr("action_success").into(),
            Err(error) => self
                .tr("action_failed")
                .replace("{error}", &error.to_string()),
        };
        if minimized_changed || (recapture && action == WindowAction::ToggleTopmost) {
            return self.sync_window(hwnd, placement);
        }
        if recapture {
            self.request_previews(Some(hwnd))
        } else {
            Task::none()
        }
    }
}
