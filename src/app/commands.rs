use super::{App, Message};
use crate::model::{WindowAction, WindowTarget};
use crate::win32;
use iced::Task;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Command {
    MoveToScreen(usize),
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
        let screen = match command {
            Command::Action(action) => return self.perform_action(target.hwnd, action),
            Command::MoveToScreen(index) => index,
            Command::Center => win.screen,
        };
        self.status = match win32::move_window_to_screen(target.hwnd, screen, &self.screens) {
            Ok(_) => format!("已移动到屏幕 {}", screen + 1),
            Err(error) => format!("移动失败: {error}"),
        };
        Task::none()
    }

    fn perform_action(&mut self, hwnd: usize, action: WindowAction) -> Task<Message> {
        let result = win32::apply_window_action(hwnd, action);
        let recapture = result.is_ok()
            && matches!(action, WindowAction::ToggleTopmost | WindowAction::Activate);
        self.status = match result {
            Ok(()) => "操作成功".into(),
            Err(error) => format!("操作失败: {error}"),
        };
        if recapture {
            self.request_previews(Some(hwnd))
        } else {
            Task::none()
        }
    }
}
