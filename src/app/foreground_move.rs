use crate::global_hotkey::{channel, set_move_foreground_sender};
use iced::futures::StreamExt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ForegroundMoveMessage {
    Pressed,
}

pub(super) fn subscription() -> iced::Subscription<ForegroundMoveMessage> {
    iced::Subscription::run(activate_stream)
}

fn activate_stream() -> impl iced::futures::Stream<Item = ForegroundMoveMessage> {
    iced::futures::stream::unfold((), |()| async move {
        let (sender, mut receiver) = channel();
        set_move_foreground_sender(sender);
        loop {
            match receiver.next().await {
                Some(()) => return Some((ForegroundMoveMessage::Pressed, ())),
                None => return None,
            }
        }
    })
}
