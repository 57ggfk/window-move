use super::{App, Message};
use crate::global_hotkey::{
    modifier_caps, HotKey, HIDE_FOREGROUND_ID, MOVE_FOREGROUND_ID, TOGGLE_ID,
};
use iced::advanced::widget::Id;
use iced::keyboard::Modifiers;
use iced::widget::{column, container, row, text};
use iced::{Alignment, Element, Task};

mod button;
use button::button;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Action {
    Toggle,
    Move,
    Hide,
}

impl Action {
    pub(super) const ALL: [Self; 3] = [Self::Toggle, Self::Move, Self::Hide];

    pub(super) fn id(self) -> i32 {
        [TOGGLE_ID, MOVE_FOREGROUND_ID, HIDE_FOREGROUND_ID][self as usize]
    }

    pub(super) fn label(self) -> &'static str {
        ["toggle_hotkey", "foreground_hotkey", "hide_foreground"][self as usize]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Control {
    Record(Action),
    Clear(Action),
    Retry(Action),
}

impl Control {
    pub(super) fn id(self) -> &'static str {
        match self {
            Self::Record(a) => [
                "toggle-binding",
                "foreground-binding",
                "hide-foreground-binding",
            ][a as usize],
            Self::Clear(a) => {
                ["toggle-clear", "foreground-clear", "hide-foreground-clear"][a as usize]
            }
            Self::Retry(a) => {
                ["toggle-retry", "foreground-retry", "hide-foreground-retry"][a as usize]
            }
        }
    }

    pub(super) fn from_id(id: &Id) -> Option<Self> {
        Action::ALL
            .into_iter()
            .flat_map(|a| [Self::Record(a), Self::Clear(a), Self::Retry(a)])
            .find(|control| Id::new(control.id()) == *id)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Event {
    Focus(Option<Control>),
    Activate(Control),
    Preview(Modifiers),
    Capture(Option<HotKey>),
    Invalid,
    Cancel,
}

impl App {
    pub(super) fn cancel_recording(&mut self) {
        if self.recording.take().is_some() {
            self.hotkeys.finish_recording();
            self.status.clear();
            self.hotkey_modifiers = Modifiers::empty();
        }
    }

    pub(super) fn update_recorder(&mut self, event: Event) -> Task<Message> {
        if self.settings.is_none() || self.blurred || self.hidden_panel {
            return Task::none();
        }
        match event {
            Event::Focus(focus) => {
                if self.recording.map(Control::Record) != focus {
                    self.cancel_recording();
                }
                self.hotkey_focus = focus;
            }
            Event::Activate(control) if !self.composing => {
                self.menu.cancel();
                self.template_menu.cancel();
                self.cancel_recording();
                self.hotkey_focus = Some(control);
                match control {
                    Control::Record(action) => {
                        self.hotkeys.start_recording();
                        self.recording = Some(action);
                        self.status.clear();
                    }
                    Control::Clear(action) | Control::Retry(action) => {
                        let key = match control {
                            Control::Retry(_) => self.configured[action as usize],
                            _ => None,
                        };
                        if self.save_global_hotkey(action, key) {
                            // The clear button is now disabled, or Retry disappeared.
                            let target = Control::Record(action);
                            self.hotkey_focus = Some(target);
                            return iced::widget::operation::focus(target.id());
                        }
                    }
                }
            }
            Event::Preview(modifiers) if self.recording.is_some() => {
                self.hotkey_modifiers = modifiers
            }
            Event::Invalid if self.recording.is_some() => {
                self.status = self.tr("hotkey_invalid").into()
            }
            Event::Capture(key) => {
                let Some(action) = self.recording else {
                    return Task::none();
                };
                if let Some(reserved) = key.filter(|key| key.reserved()) {
                    self.status = self
                        .tr("hotkey_reserved")
                        .replace("{key}", &reserved.to_string());
                    return Task::none();
                }
                self.cancel_recording();
                self.save_global_hotkey(action, key);
            }
            Event::Cancel => self.cancel_recording(),
            _ => {}
        }
        Task::none()
    }

    pub(super) fn hotkey_caps(&self, action: Action) -> Vec<String> {
        if self.recording == Some(action) {
            let m = self.hotkey_modifiers;
            modifier_caps(m.control(), m.alt(), m.shift(), m.logo())
        } else {
            self.configured[action as usize]
                .map(HotKey::caps)
                .unwrap_or_default()
        }
    }

    pub(super) fn hotkey_prompt(&self, action: Action) -> &'static str {
        self.tr(if self.recording == Some(action) {
            "hotkey_listening"
        } else {
            "hotkey_unset"
        })
    }

    pub(super) fn hotkey_row(&self, action: Action) -> Element<'_, Message> {
        let index = action as usize;
        let caps = self.hotkey_caps(action);
        let content: Element<'_, Message> = if caps.is_empty() {
            text(self.hotkey_prompt(action)).size(13).into()
        } else {
            let mut keys = row![].spacing(3).align_y(Alignment::Center);
            for cap in caps {
                keys = keys.push(
                    container(text(cap).size(11))
                        .padding([2, 4])
                        .style(container::bordered_box),
                );
            }
            keys.wrap().into()
        };
        let record = button(
            Control::Record(action),
            content,
            true,
            self.recording == Some(action),
        );
        let mut actions = row![].spacing(6).align_y(Alignment::Center);
        if self.hotkey_errors[index].is_some() {
            actions = actions
                .push(
                    text(self.tr("hotkey_inactive"))
                        .size(12)
                        .style(text::danger),
                )
                .push(button(
                    Control::Retry(action),
                    text(self.tr("hotkey_retry")).size(12),
                    true,
                    false,
                ));
        }
        actions = actions.push(button(
            Control::Clear(action),
            text(self.tr("hotkey_clear")).size(12),
            self.configured[index].is_some(),
            false,
        ));
        column![text(self.tr(action.label())).size(14), record, actions]
            .spacing(4)
            .into()
    }
}
