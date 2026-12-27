use super::{App, Message};
use crate::model::{is_offscreen, Screen, ScreenTarget, WindowAction, WindowState, WindowTarget};
use crate::win32;
use iced::Task;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Command {
    MoveToScreen(ScreenTarget),
    MoveToCursor,
    RecoverOffscreen,
    Center,
    Action(WindowAction),
}

pub(super) const ACTIONS: [(&str, Command); 7] = [
    ("居中到当前屏幕", Command::Center),
    ("激活到前台", Command::Action(WindowAction::Activate)),
    ("最大化", Command::Action(WindowAction::Maximize)),
    ("最小化", Command::Action(WindowAction::Minimize)),
    ("还原", Command::Action(WindowAction::Restore)),
    (
        "置顶/取消置顶",
        Command::Action(WindowAction::ToggleTopmost),
    ),
    ("关闭", Command::Action(WindowAction::Close)),
];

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
        if self.selected != Some(target.hwnd) {
            return Task::none();
        }
        let Some(win) = self
            .selected_window()
            .filter(|w| w.target() == target && win32::is_current(target))
        else {
            self.selected = None;
            self.status = "目标窗口已失效，请刷新后重新选择".into();
            return Task::none();
        };
        if command == Command::RecoverOffscreen {
            let rect = win.rect;
            let state = win.state;
            if state != WindowState::Normal || !is_offscreen(&rect, &self.screens) {
                self.status = "窗口已可见或状态改变，无需找回".into();
                return Task::none();
            }
        }
        if let Command::Action(action) = command {
            return self.perform_action(win.hwnd, action);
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
        let destination = match command {
            Command::MoveToScreen(screen) => Some(screen),
            Command::MoveToCursor => {
                screen_at_cursor(&screens, win32::cursor_position()?).map(|(_, screen)| screen)
            }
            Command::RecoverOffscreen => {
                screen_at_cursor(&screens, win32::cursor_position()?).map(|(_, screen)| screen)
            }
            Command::Center => Some(before.screen()),
            Command::Action(_) => unreachable!(),
        };
        let screen = destination
            .and_then(|screen| screen.index_in(&screens))
            .ok_or_else(|| std::io::Error::other("目标屏幕已断开、发生变化或鼠标不在任何屏幕上"))?;
        if !win32::is_current(target) {
            return Err(std::io::Error::other("目标窗口已失效"));
        }
        win32::move_window_to_screen(target.hwnd, screen, &screens)?;
        let after = win32::window_placement(target.hwnd)
            .filter(|_| win32::is_current(target))
            .ok_or_else(|| std::io::Error::other("无法读取移动后的窗口位置"))?;
        if after.monitor != screens[screen].monitor {
            return Err(std::io::Error::other("窗口没有移到指定屏幕"));
        }
        if before.changed(after) {
            self.last_move = Some(before);
        }
        self.status = self
            .screens
            .iter()
            .position(|known| known.monitor == after.monitor)
            .map_or_else(
                || "窗口已移动，请刷新屏幕列表".into(),
                |index| format!("已移动到屏幕 {}", index + 1),
            );
        Ok(after)
    }

    pub(super) fn undo_move(&mut self) -> Task<Message> {
        if self.drag.is_some() || self.menu.state.is_open() {
            return Task::none();
        }
        let Some(previous) = self.last_move else {
            return Task::none();
        };
        if !win32::is_current(previous.target) {
            self.last_move = None;
            self.status = "撤销失败: 目标窗口已失效".into();
            return Task::none();
        }
        match win32::enumerate_screens()
            .and_then(|screens| win32::restore_position(previous, &screens))
        {
            Ok(placement) => {
                self.last_move = None;
                self.status = "已撤销上次移动".into();
                self.sync_window(previous.target.hwnd, Some(placement))
            }
            Err(error) => {
                self.status = format!("撤销失败: {error}");
                Task::none()
            }
        }
    }

    fn perform_action(&mut self, hwnd: usize, action: WindowAction) -> Task<Message> {
        let result = win32::apply_window_action(hwnd, action);
        let recapture = result.is_ok()
            && matches!(action, WindowAction::ToggleTopmost | WindowAction::Activate);
        self.status = match result {
            Ok(()) => self.tr("action_success").into(),
            Err(error) => self
                .tr("action_failed")
                .replace("{error}", &error.to_string()),
        };
        if recapture {
            self.request_previews(Some(hwnd))
        } else {
            Task::none()
        }
    }
}
