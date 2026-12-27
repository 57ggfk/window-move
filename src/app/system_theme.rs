use iced::futures::StreamExt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SystemThemeMessage {
    Changed,
}

pub(super) fn subscription() -> iced::Subscription<SystemThemeMessage> {
    iced::Subscription::run(activate_stream)
}

fn activate_stream() -> impl iced::futures::Stream<Item = SystemThemeMessage> {
    iced::futures::stream::unfold((), |()| async move {
        let (sender, mut receiver) = iced::futures::channel::mpsc::channel(4);
        crate::win32::set_system_theme_sender(sender);
        loop {
            match receiver.next().await {
                Some(()) => return Some((SystemThemeMessage::Changed, ())),
                None => return None,
            }
        }
    })
}
