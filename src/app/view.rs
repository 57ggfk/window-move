use super::commands::{Command, ACTIONS};
use super::{shortcuts, App, Message, ThumbnailMode, ViewMode};
use crate::layout::LayoutDirection;
use iced::widget::{button, column, container, row, scrollable, text, text_input};
use iced::{Alignment, Element, Length};
use iced_cube::toggle_group::{self, toggle_group};

/// Truncate a title so it fits within `max_chars` display columns.
pub(super) fn truncate_title(title: &str, max_chars: usize) -> String {
    if title.chars().count() <= max_chars {
        return title.to_string();
    }
    let mut out = String::new();
    for ch in title.chars().take(max_chars.saturating_sub(3)) {
        out.push(ch);
    }
    out.push_str("...");
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Section {
    ForegroundHotKey,
}

impl App {
    pub(super) fn view(&self) -> Element<'_, Message> {
        let toolbar = self.toolbar();
        let main: Element<'_, Message> = match self.view.mode() {
            ViewMode::List => self.list_view().into(),
            ViewMode::Layout => self.layout_view().into(),
        };
        let side: Element<'_, Message> = match self.settings {
            Some(_) => self.settings_panel(),
            None if self.offscreen_panel => self.offscreen_panel_view(),
            None => self.side_panel(),
        };
        let content: Element<'_, Message> = row![main, side].spacing(8).width(Length::Fill).into();
        let status = if self.status.is_empty() {
            text(
                self.tr("screen_status")
                    .replacen("{}", &self.screens.len().to_string(), 1)
                    .replacen("{}", &self.windows.len().to_string(), 1),
            )
        } else {
            text(&self.status)
        };
        let undo = button(self.tr("undo")).on_press_maybe(
            (self.last_move.is_some() && self.drag.is_none() && !self.menu.state.is_open())
                .then_some(Message::UndoMove),
        );
        let status_bar =
            row![container(status).padding(6).width(Length::Fill), undo].align_y(Alignment::Center);
        let view = column![toolbar, content, status_bar].padding(8).spacing(6);
        self.route_input(view.into())
    }

    fn side_panel(&self) -> Element<'_, Message> {
        let Some(win) = self.selected_window() else {
            return container(
                column![
                    text(self.tr("window_actions")).size(16),
                    text(self.tr("no_selection")).size(12),
                    text(self.tr("select_hint")).size(11),
                ]
                .spacing(6),
            )
            .padding(10)
            .width(220)
            .height(Length::Fill)
            .style(container::rounded_box)
            .into();
        };
        let mut menu = column![
            text(self.tr("window_actions")).size(16),
            text(truncate_title(&win.title, 30)).size(13),
            text(&win.program).size(12),
        ]
        .spacing(4);
        let target = win.target();
        for (index, screen) in self.screens.iter().enumerate() {
            menu = menu.push(
                button(text(format!("{} {}", self.tr("move_to_screen"), index + 1)))
                    .on_press(Message::Run(target, Command::MoveToScreen(screen.target())))
                    .width(Length::Fill),
            );
        }
        for (label, command) in ACTIONS {
            menu = menu.push(button(label).on_press(Message::Run(target, command)));
        }
        menu = menu.push(
            button(self.tr("move_to_cursor")).on_press(Message::Run(target, Command::MoveToCursor)),
        );
        container(scrollable(menu))
            .padding(10)
            .width(220)
            .height(Length::Fill)
            .style(container::rounded_box)
            .into()
    }

    fn settings_panel(&self) -> Element<'_, Message> {
        let binding = text_input("如 ctrl+alt+space 或 off", &self.hotkey_setting)
            .on_input(Message::HotKeyInput)
            .on_submit(Message::SaveHotKey)
            .padding(4);
        let foreground = text_input("如 ctrl+alt+m 或 off", &self.foreground_hotkey_setting)
            .on_input(Message::ForegroundHotKeyInput)
            .on_submit(Message::SaveForegroundHotKey)
            .padding(4);
        let exclusion = text_input("program:notepad.exe; title:secret", &self.exclusion_input)
            .on_input(Message::ExclusionInput)
            .on_submit(Message::SaveExclusionRules)
            .padding(4);
        column![
            text(self.tr("settings_center")).size(16),
            text(self.tr("toggle_hotkey")),
            binding,
            button(self.tr("save_hotkey")).on_press(Message::SaveHotKey),
            text(self.tr("foreground_hotkey")),
            foreground,
            button(self.tr("save_foreground_hotkey")).on_press(Message::SaveForegroundHotKey),
            text(self.tr("exclusion_rules")),
            exclusion,
            button(self.tr("save_exclusion_rules")).on_press(Message::SaveExclusionRules),
            button(self.tr("clear_exclusion_rules")).on_press(Message::ClearExclusionRules),
            button(if self.privacy_mode {
                self.tr("privacy_mode_on")
            } else {
                self.tr("privacy_mode_off")
            })
            .on_press(Message::TogglePrivacyMode),
            text(self.tr("view_prefs")),
            button("缩略图：大/小/紧凑").on_press(Message::ThumbnailModeSelected(
                match self.thumb {
                    super::ThumbnailMode::Large => super::ThumbnailMode::Small,
                    super::ThumbnailMode::Small => super::ThumbnailMode::Compact,
                    super::ThumbnailMode::Compact => super::ThumbnailMode::Large,
                }
            )),
            button("布局方向：自动/竖向").on_press(Message::LayoutDirectionSelected(
                match self.direction {
                    LayoutDirection::Auto => LayoutDirection::Portrait,
                    LayoutDirection::Portrait => LayoutDirection::Auto,
                }
            )),
            button(self.tr("restore_defaults")).on_press(Message::RestoreDefaults),
            button(self.tr("language")).on_press(Message::LanguageSelected(
                match self.language_mode {
                    crate::settings::LanguageMode::System =>
                        crate::settings::LanguageMode::SimplifiedChinese,
                    crate::settings::LanguageMode::SimplifiedChinese =>
                        crate::settings::LanguageMode::TraditionalChinese,
                    crate::settings::LanguageMode::TraditionalChinese =>
                        crate::settings::LanguageMode::English,
                    crate::settings::LanguageMode::English => crate::settings::LanguageMode::System,
                }
            )),
            button(self.tr("theme")).on_press(Message::ThemeModeSelected(match self.theme_mode {
                crate::settings::ThemeMode::System => crate::settings::ThemeMode::Light,
                crate::settings::ThemeMode::Light => crate::settings::ThemeMode::Dark,
                crate::settings::ThemeMode::Dark => crate::settings::ThemeMode::System,
            })),
            button(self.tr("back")).on_press(Message::SettingsSection(None)),
        ]
        .spacing(6)
        .padding(10)
        .width(220)
        .height(Length::Fill)
        .into()
    }

    pub(super) fn toolbar(&self) -> Element<'_, Message> {
        let view_switch = toggle_group(&self.view.group)
            .variant(toggle_group::Variant::Outline)
            .on_event(Message::ViewChanged);
        let tool = match self.view.mode() {
            ViewMode::List => {
                let (label, next) = match self.thumb {
                    ThumbnailMode::Large => ("大缩略图", ThumbnailMode::Small),
                    ThumbnailMode::Small => ("小缩略图", ThumbnailMode::Compact),
                    ThumbnailMode::Compact => ("紧凑", ThumbnailMode::Large),
                };
                button(label).on_press(Message::ThumbnailMode(next))
            }
            ViewMode::Layout => {
                let (label, next) = match self.direction {
                    LayoutDirection::Auto => ("自动", LayoutDirection::Portrait),
                    LayoutDirection::Portrait => ("竖向", LayoutDirection::Auto),
                };
                button(label).on_press(Message::Direction(next))
            }
        };
        let search = text_input(self.tr("search"), &self.query)
            .id(shortcuts::SEARCH)
            .on_submit(Message::SearchSubmitted)
            .on_input(Message::Query)
            .padding(4)
            .width(180);
        row![
            view_switch,
            tool,
            search,
            iced::widget::toggler(self.manager_topmost)
                .label(self.tr("always_on_top"))
                .on_toggle(|_| Message::ToggleManagerTopmost),
            button(self.tr("offscreen"))
                .on_press(Message::ShowOffscreenPanel(!self.offscreen_panel)),
            button(self.tr("settings"))
                .on_press(Message::SettingsSection(Some(Section::ForegroundHotKey))),
            button(self.tr("refresh")).on_press(Message::Refresh),
        ]
        .spacing(6)
        .align_y(Alignment::Center)
        .wrap()
        .into()
    }

    fn offscreen_panel_view(&self) -> Element<'_, Message> {
        let mut content = column![text(self.tr("offscreen_title")).size(16)];
        if self.offscreen_candidates().is_empty() {
            content = content.push(text(self.tr("offscreen_empty")).size(12));
        } else {
            for win in &self.windows {
                if win.state != crate::model::WindowState::Normal
                    || !crate::model::is_offscreen(&win.rect, &self.screens)
                {
                    continue;
                }
                content = content.push(
                    button(column![
                        text(truncate_title(&win.title, 24)).size(12),
                        text(&win.program).size(11),
                    ])
                    .on_press(Message::Run(win.target(), Command::RecoverOffscreen))
                    .width(Length::Fill),
                );
            }
        }
        content =
            content.push(button(self.tr("back")).on_press(Message::ShowOffscreenPanel(false)));
        container(scrollable(content))
            .padding(10)
            .width(220)
            .height(Length::Fill)
            .style(container::rounded_box)
            .into()
    }
}
