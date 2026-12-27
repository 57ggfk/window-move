use crate::global_hotkey::{channel, set_sender};
use iced::futures::StreamExt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ToggleMessage {
    Pressed,
}

pub(super) fn subscription() -> iced::Subscription<ToggleMessage> {
    iced::Subscription::run(activate_stream)
}

fn activate_stream() -> impl iced::futures::Stream<Item = ToggleMessage> {
    iced::futures::stream::unfold((), |()| async move {
        let (sender, mut receiver) = channel();
        set_sender(sender);
        loop {
            match receiver.next().await {
                Some(()) => return Some((ToggleMessage::Pressed, ())),
                None => return None,
            }
        }
    })
}

pub(super) fn toggle() -> std::io::Result<bool> {
    let hwnd = unsafe { crate::win32::manager_hwnd() };
    if hwnd == 0 {
        return Err(std::io::Error::other("无法定位管理器窗口"));
    }
    if crate::win32::is_foreground(hwnd) {
        return Ok(true);
    }
    crate::win32::recall_with_window(hwnd)?;
    Ok(false)
}
