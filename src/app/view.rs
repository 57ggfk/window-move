use super::commands::{action_label, Command, ACTIONS};
use super::{shortcuts, App, Message, ThumbnailMode, ViewMode};
use crate::layout::LayoutDirection;
use crate::templates::{target_screen_index, LayoutTemplate};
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
        let status = if !self.status.is_empty() {
            text(&self.status)
        } else if self.hotkey_errors.iter().any(|error| !error.is_empty()) {
            text(self.hotkey_errors.join(" ").trim().to_owned())
        } else {
            text(
                self.tr("screen_status")
                    .replacen("{}", &self.screens.len().to_string(), 1)
                    .replacen("{}", &self.windows.len().to_string(), 1),
            )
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
        if self.is_batch_selection() {
            return self.batch_panel();
        }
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
        let cursor = crate::win32::cursor_position()
            .ok()
            .and_then(|point| super::commands::screen_at_cursor(&self.screens, point))
            .map(|(index, _)| index);
        let selected_screen = self.screens.get(win.screen).map(|screen| screen.monitor);
        let screen_index = target_screen_index(
            &self.screens,
            cursor,
            selected_screen.and_then(|monitor| {
                self.screens
                    .iter()
                    .position(|screen| screen.monitor == monitor)
            }),
        );
        if let Some(index) = screen_index {
            menu = menu.push(
                text(
                    self.tr("template_screen")
                        .replace("{screen}", &(index + 1).to_string()),
                )
                .size(11),
            );
        }
        for (index, screen) in self.screens.iter().enumerate() {
            menu = menu.push(
                button(text(format!("{} {}", self.tr("move_to_screen"), index + 1)))
                    .on_press(Message::Run(target, Command::MoveToScreen(screen.target())))
                    .width(Length::Fill),
            );
        }
        menu = menu.push(text(self.tr("layout_templates")).size(12));
        for template in LayoutTemplate::ALL
            .iter()
            .filter(|template| !template.is_arrangement())
        {
            menu = menu.push(
                button(self.tr(template.label_key()))
                    .on_press(Message::Template(target, *template))
                    .width(Length::Fill),
            );
        }
        menu = menu.push(text(self.tr("quick_arrange")).size(12));
        for template in LayoutTemplate::ALL
            .iter()
            .filter(|template| template.is_arrangement())
        {
            menu = menu.push(
                button(self.tr(template.label_key()))
                    .on_press(Message::Template(target, *template))
                    .width(Length::Fill),
            );
        }
        for (label, command) in ACTIONS {
            let label = if label == "center" {
                self.tr("template_center")
            } else {
                action_label(label)
            };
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

    /// Sidebar for two or more selected windows. Every action shows a preview
    /// first; nothing moves until the user confirms it.
    fn batch_panel(&self) -> Element<'_, Message> {
        let count = self.multi_select().count();
        let mut panel = column![
            text(self.tr("batch_title")).size(16),
            text(
                self.tr("batch_selected_count")
                    .replace("{count}", &count.to_string())
            )
            .size(12),
        ]
        .spacing(6);
        if let Some(preview) = self.batch_preview() {
            return self.batch_preview_panel(preview);
        }
        for win in &self.windows {
            if !self.multi_select().is_selected(win.hwnd) {
                continue;
            }
            panel = panel.push(text(format!("• {}", truncate_title(&win.title, 26))).size(12));
        }
        panel = panel.push(text(self.tr("move_to_screen")).size(12));
        for index in 0..self.screens.len() {
            panel = panel.push(
                button(text(format!("{} {}", self.tr("move_to_screen"), index + 1)))
                    .on_press(Message::BatchMovePreview(index))
                    .width(Length::Fill),
            );
        }
        panel = panel.push(text(self.tr("layout_templates")).size(12));
        for template in LayoutTemplate::ALL
            .iter()
            .filter(|template| !template.is_arrangement())
        {
            panel = panel.push(
                button(self.tr(template.label_key()))
                    .on_press(Message::BatchTemplatePreview(*template))
                    .width(Length::Fill),
            );
        }
        panel =
            panel.push(button(self.tr("batch_save_layout")).on_press(Message::SaveLayoutPreview));
        panel = panel
            .push(button(self.tr("batch_restore_layout")).on_press(Message::RestoreLayoutPreview));
        container(scrollable(panel))
            .padding(10)
            .width(220)
            .height(Length::Fill)
            .style(container::rounded_box)
            .into()
    }

    fn batch_preview_panel(
        &self,
        preview: &super::multi_select::BatchPreview,
    ) -> Element<'_, Message> {
        use super::multi_select::BatchKind;
        let heading = match preview.kind {
            BatchKind::Move => self.tr("batch_preview_move").to_string(),
            BatchKind::Template(template) => self
                .tr("batch_preview_template")
                .replace("{template}", self.tr(template.label_key())),
            BatchKind::Restore => self.tr("batch_preview_restore").to_string(),
        };
        let heading = if matches!(preview.kind, BatchKind::Restore) {
            heading
        } else {
            format!(
                "{heading} {}",
                self.tr("batch_preview_screen")
                    .replace("{screen}", &(preview.screen + 1).to_string())
            )
        };
        let mut panel = column![
            text(heading).size(14),
            text(self.tr("batch_preview_hint")).size(11),
        ]
        .spacing(6);
        for win in &preview.windows {
            panel = panel.push(text(format!("• {}", truncate_title(&win.title, 26))).size(12));
        }
        for item in &preview.unresolved {
            let mut line = column![text(format!(
                "? {} ({})",
                truncate_title(&item.saved.title, 24),
                self.tr(if item.ambiguous.is_empty() {
                    "layout_restore_missing_item"
                } else {
                    "layout_restore_ambiguous_item"
                })
            ))
            .size(12)];
            if !item.ambiguous.is_empty() {
                for hwnd in &item.ambiguous {
                    let title = self
                        .windows
                        .iter()
                        .find(|win| win.hwnd == *hwnd)
                        .map(|win| truncate_title(&win.title, 22))
                        .unwrap_or_default();
                    line = line.push(
                        button(text(format!("↦ {title}")).size(11))
                            .on_press(Message::ResolveRestoreMatch(item.saved.hwnd, *hwnd)),
                    );
                }
            }
            panel = panel.push(line.spacing(2));
        }
        let unresolved_blocks = preview
            .unresolved
            .iter()
            .any(|item| !item.ambiguous.is_empty());
        panel = panel.push(
            button(self.tr("batch_confirm"))
                .on_press_maybe((!unresolved_blocks).then_some(Message::ConfirmBatch)),
        );
        panel = panel.push(button(self.tr("batch_cancel")).on_press(Message::CancelBatch));
        container(scrollable(panel))
            .padding(10)
            .width(220)
            .height(Length::Fill)
            .style(container::rounded_box)
            .into()
    }

    fn settings_panel(&self) -> Element<'_, Message> {
        let binding = text_input("如 ctrl+alt+space 或 off", &self.hotkey_setting)
            .id("toggle-binding")
            .on_input(Message::HotKeyInput)
            .on_submit(Message::SaveHotKey)
            .padding(4);
        let foreground = text_input("如 ctrl+alt+m 或 off", &self.foreground_hotkey_setting)
            .id("foreground-binding")
            .on_input(Message::ForegroundHotKeyInput)
            .on_submit(Message::SaveForegroundHotKey)
            .padding(4);
        let exclusion = text_input("program:notepad.exe; title:secret", &self.exclusion_input)
            .id("exclusion-rules")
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
            button(if self.startup_mode == crate::settings::StartupMode::Auto {
                self.tr("autostart_on")
            } else {
                self.tr("autostart_off")
            })
            .on_press(Message::ToggleStartup),
            button(self.tr("check_update"))
                .on_press_maybe((!self.update_checking).then_some(Message::CheckUpdate)),
            text(
                self.tr("current_version")
                    .replace("{version}", crate::update_check::CURRENT_VERSION),
            )
            .size(11),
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
            button("两种视图排列：自动/竖向").on_press(Message::Direction(match self.direction {
                LayoutDirection::Auto => LayoutDirection::Portrait,
                LayoutDirection::Portrait => LayoutDirection::Auto,
            })),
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
        let mut toolbar = row![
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
        .into();
        if self.selected_window().is_some() {
            let template_button =
                button(self.tr("layout_templates")).on_press(Message::TemplateMenuToggle);
            toolbar = row![toolbar, self.template_menu.view(template_button),]
                .spacing(6)
                .align_y(Alignment::Center)
                .wrap()
                .into();
        }
        toolbar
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
