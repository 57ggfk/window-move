use super::commands::{Command, ACTIONS};
use super::{shortcuts, App, Message, ThumbnailMode, ViewMode};
use crate::layout::LayoutDirection;
use crate::settings::{LanguageMode, PrivacyMode};
use crate::templates::{ArrangeMode, ArrangeSkipReason, LayoutTemplate};
use crate::win32;
use iced::widget::{column, container, row, scrollable, text, Column};
use iced::{Alignment, Element, Length};
use iced_cube::primitives::{
    button::{Size, Variant},
    input::Shortcuts,
};
use iced_cube::toggle_group::{self, toggle_group};
use iced_cube::{button, input, lucide, switch, toolbar};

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Tool {
    Offscreen,
    Settings,
    Refresh,
}

pub(super) fn tools(language: crate::i18n::Language) -> toolbar::State<Tool> {
    let label = |key| crate::i18n::tr(language, key);
    toolbar::State::new([
        toolbar::button(Tool::Offscreen, lucide!(MonitorUp), label("offscreen")),
        toolbar::button(Tool::Settings, lucide!(Settings), label("settings")),
        toolbar::button(Tool::Refresh, lucide!(RefreshCw), label("refresh")),
    ])
}

#[derive(Clone, Copy, PartialEq)]
struct LanguageChoice {
    mode: LanguageMode,
    label: &'static str,
}

impl std::fmt::Display for LanguageChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.label)
    }
}

fn action<'a>(
    label: impl text::IntoFragment<'a>,
) -> iced_cube::primitives::button::Button<'a, Message> {
    button(label)
        .size(Size::Sm)
        .variant(Variant::Outline)
        .width(Length::Fill)
        .align_x(Alignment::Start)
}

fn side_scroll(content: Column<'_, Message>) -> Element<'_, Message> {
    container(
        scrollable(
            content
                .padding(iced::Padding::ZERO.right(14))
                .width(Length::Fill),
        )
        .id(shortcuts::SIDEBAR)
        .height(Length::Fill),
    )
    .id("side-panel")
    .padding(8)
    .width(220)
    .height(Length::Fill)
    .style(container::bordered_box)
    .into()
}

impl App {
    pub(super) fn view(&self) -> Element<'_, Message> {
        if self.hidden() {
            return iced::widget::space().into();
        }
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
        let base: Element<'_, Message> = row![main, side].spacing(8).width(Length::Fill).into();
        let content: Element<'_, Message> = if self.hidden_panel {
            iced::widget::stack![base, self.hidden_panel_view()].into()
        } else {
            base
        };
        let status = if !self.status.is_empty() {
            text(&self.status)
        } else if self.hotkey_errors.iter().any(Option::is_some) || self.hide_hotkey_error.is_some()
        {
            let mut warnings = ["toggle_hotkey", "foreground_hotkey"]
                .iter()
                .zip(&self.hotkey_errors)
                .filter_map(|(key, failure)| {
                    let (binding, error) = failure.as_ref()?;
                    Some(format!(
                        "{} {binding} · {} ({})",
                        self.tr(key),
                        self.tr("hotkey_unavailable"),
                        crate::i18n::errors::describe(self.language, error)
                    ))
                })
                .collect::<Vec<_>>();
            if let Some((binding, error)) = self.hide_hotkey_error.as_ref() {
                warnings.push(format!(
                    "{} {binding} · {} ({})",
                    self.tr("hide_foreground"),
                    self.tr("hotkey_unavailable"),
                    crate::i18n::errors::describe(self.language, error)
                ));
            }
            text(warnings.join(" "))
        } else if self.tray_unavailable && self.close_action == crate::settings::CloseAction::Tray {
            text(self.tr("tray_unavailable"))
        } else {
            text(
                self.tr("screen_status")
                    .replacen("{}", &self.screens.len().to_string(), 1)
                    .replacen("{}", &self.windows.len().to_string(), 1),
            )
        };
        let undo = button(self.tr("undo"))
            .size(Size::Sm)
            .variant(Variant::Secondary)
            .on_press_maybe(
                (self.last_move.is_some() && self.drag.is_none() && !self.menu.state.is_open())
                    .then_some(Message::UndoMove),
            );
        let undo_hidden = button(self.tr("hidden_undo"))
            .size(Size::Sm)
            .variant(Variant::Secondary)
            .on_press_maybe(self.hidden_has_undo().then_some(Message::UndoHidden));
        let status_bar = row![
            container(
                scrollable(container(status.size(13)).padding(iced::Padding::ZERO.right(14)))
                    .height(Length::Shrink)
            )
            .max_height(52)
            .width(Length::Fill),
            undo_hidden,
            undo
        ]
        .spacing(8)
        .align_y(Alignment::Center);
        let view = column![toolbar, content, status_bar].padding(8).spacing(6);
        self.route_input(view.into())
    }

    fn side_panel(&self) -> Element<'_, Message> {
        if let Some(preview) = self.arrange_preview.as_ref() {
            return self.arrange_preview_panel(preview);
        }
        if self.is_batch_selection() {
            return self.batch_panel();
        }
        let Some(win) = self.selected_window().filter(|win| {
            self.view.mode() == ViewMode::Layout
                || crate::search::window_matches_query(win, &self.query)
        }) else {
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
            text(truncate_title(&win.program, 24))
                .size(12)
                .wrapping(text::Wrapping::WordOrGlyph),
        ]
        .spacing(4);
        let target = win.target();
        if win.screen < self.screens.len() {
            let index = win.screen;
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
                action(format!("{} {}", self.tr("move_to_screen"), index + 1))
                    .variant(Variant::Primary)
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
                action(self.tr(template.label_key()))
                    .on_press(Message::Run(target, Command::Template(*template)))
                    .width(Length::Fill),
            );
        }
        menu = menu.push(text(self.tr("arrange_current_screen")).size(12));
        for template in LayoutTemplate::ALL
            .iter()
            .filter(|template| template.is_arrangement())
        {
            menu = menu.push(
                action(self.tr(template.label_key()))
                    .on_press(Message::ArrangeCurrentPreview(*template))
                    .width(Length::Fill),
            );
        }
        menu = menu.push(iced_cube::separator());
        menu = menu.push(
            iced::widget::button(text(self.tr("move_to_cursor")).size(13))
                .style(iced::widget::button::secondary)
                .width(Length::Fill)
                .on_press(Message::Run(target, Command::MoveToCursor)),
        );
        for (label, command) in ACTIONS {
            let variant = if command == Command::Action(crate::model::WindowAction::Close) {
                Variant::Destructive
            } else {
                Variant::Outline
            };
            menu = menu.push(
                action(self.tr(label))
                    .variant(variant)
                    .on_press(Message::Run(target, command)),
            );
        }
        side_scroll(menu)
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
                action(format!("{} {}", self.tr("move_to_screen"), index + 1))
                    .variant(Variant::Primary)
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
                action(self.tr(template.label_key()))
                    .on_press(Message::BatchTemplatePreview(*template))
                    .width(Length::Fill),
            );
        }
        panel = panel.push(text(self.tr("arrange_selected_windows")).size(12));
        for template in LayoutTemplate::ALL
            .iter()
            .filter(|template| template.is_arrangement())
        {
            panel = panel.push(
                action(self.tr(template.label_key()))
                    .on_press(Message::ArrangeSelectedPreview(*template))
                    .width(Length::Fill),
            );
        }
        panel =
            panel.push(action(self.tr("batch_save_layout")).on_press(Message::SaveLayoutPreview));
        panel = panel
            .push(action(self.tr("batch_restore_layout")).on_press(Message::RestoreLayoutPreview));
        panel = panel.push(
            action(format!("{} ({})", self.tr("hide"), count))
                .variant(Variant::Destructive)
                .on_press(Message::HideSelected),
        );
        side_scroll(panel)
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
        let heading = if matches!(preview.kind, BatchKind::Move) {
            format!("{heading} {}", preview.screen + 1)
        } else {
            heading
        };
        let mut panel = column![
            text(heading).size(14),
            text(self.tr("batch_preview_hint")).size(11),
        ]
        .spacing(6);
        for win in &preview.windows {
            let title = truncate_title(&win.title, 26);
            let label = if matches!(preview.kind, BatchKind::Template(_)) {
                format!(
                    "{} · {title}",
                    self.tr("batch_preview_screen")
                        .replace("{screen}", &(win.screen + 1).to_string())
                )
            } else {
                format!("• {title}")
            };
            panel = panel.push(text(label).size(12));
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
                        iced::widget::button(text(format!("↦ {title}")).size(12))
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
        let confirm = button(self.tr("batch_confirm"))
            .size(Size::Sm)
            .on_press_maybe((!unresolved_blocks).then_some(Message::ConfirmBatch));
        let cancel = button(self.tr("batch_cancel"))
            .variant(Variant::Outline)
            .size(Size::Sm)
            .on_press(Message::CancelBatch);
        column![side_scroll(panel), row![confirm, cancel].spacing(4).wrap()]
            .spacing(6)
            .width(220)
            .height(Length::Fill)
            .into()
    }

    fn arrange_preview_panel(
        &self,
        preview: &super::arrange::ArrangePreview,
    ) -> Element<'_, Message> {
        let heading = match preview.mode {
            ArrangeMode::CurrentScreen => self
                .tr("arrange_preview_current")
                .replace("{template}", self.tr(preview.template.label_key())),
            ArrangeMode::Selected => self
                .tr("arrange_preview_selected")
                .replace("{template}", self.tr(preview.template.label_key())),
        };
        let mut panel = column![
            text(heading).size(14),
            text(
                self.tr("arrange_target_screen")
                    .replace("{screen}", &(preview.screen + 1).to_string())
            )
            .size(12),
            text(self.tr("arrange_preview_hint")).size(11),
        ]
        .spacing(6);
        if preview.mode == ArrangeMode::Selected && self.screens.len() > 1 {
            panel = panel.push(text(self.tr("arrange_screen_select")).size(11));
            let mut screens = Vec::new();
            for index in 0..self.screens.len() {
                screens.push(
                    button(
                        self.tr("batch_preview_screen")
                            .replace("{screen}", &(index + 1).to_string()),
                    )
                    .size(Size::Sm)
                    .variant(if index == preview.screen {
                        Variant::Primary
                    } else {
                        Variant::Outline
                    })
                    .on_press(Message::ArrangeScreen(index))
                    .into(),
                );
            }
            panel = panel.push(row(screens).spacing(2).wrap());
        }
        panel = panel.push(
            text(
                self.tr("arrange_participants")
                    .replace("{count}", &preview.participants.len().to_string()),
            )
            .size(12),
        );
        for win in &preview.participants {
            let title = truncate_title(&win.title, 26);
            let label = if preview.mode == ArrangeMode::Selected {
                format!(
                    "• {} · {title}",
                    self.tr("batch_preview_screen")
                        .replace("{screen}", &(win.screen + 1).to_string())
                )
            } else {
                format!("• {title}")
            };
            panel = panel.push(text(label).size(12));
        }
        if !preview.skipped.is_empty() {
            panel = panel.push(
                text(
                    self.tr("arrange_skipped")
                        .replace("{count}", &preview.skipped.len().to_string()),
                )
                .size(12),
            );
            for item in &preview.skipped {
                let reason = match item.reason {
                    ArrangeSkipReason::Minimized => "arrange_skip_minimized",
                    ArrangeSkipReason::Maximized => "arrange_skip_maximized",
                    ArrangeSkipReason::Topmost => "arrange_skip_topmost",
                    ArrangeSkipReason::Offscreen => "arrange_skip_offscreen",
                    ArrangeSkipReason::InvalidBounds => "arrange_skip_invalid",
                    ArrangeSkipReason::Missing => "arrange_skip_missing",
                    ArrangeSkipReason::NoRoom => "arrange_skip_no_room",
                };
                panel = panel.push(
                    text(format!(
                        "{} · {}",
                        truncate_title(&item.title, 22),
                        self.tr(reason)
                    ))
                    .size(11),
                );
            }
        }
        let confirm = button(self.tr("batch_confirm"))
            .size(Size::Sm)
            .on_press(Message::ConfirmArrange);
        let cancel = button(self.tr("batch_cancel"))
            .variant(Variant::Outline)
            .size(Size::Sm)
            .on_press(Message::CancelArrange);
        column![side_scroll(panel), row![confirm, cancel].spacing(4).wrap()]
            .spacing(6)
            .width(220)
            .height(Length::Fill)
            .into()
    }

    pub(super) fn language_label(&self, mode: LanguageMode) -> &'static str {
        match mode {
            LanguageMode::System => self.tr("system_default"),
            LanguageMode::SimplifiedChinese => "简体中文",
            LanguageMode::TraditionalChinese => "繁體中文",
            LanguageMode::English => "English",
        }
    }

    fn appearance_settings(&self) -> Element<'_, Message> {
        let choice = |mode| LanguageChoice {
            mode,
            label: self.language_label(mode),
        };
        let options = [
            LanguageMode::System,
            LanguageMode::SimplifiedChinese,
            LanguageMode::TraditionalChinese,
            LanguageMode::English,
        ]
        .map(choice);
        let language = iced_cube::select(options.to_vec(), Some(choice(self.language_mode)))
            .width(Length::Fill)
            .on_select(|item| Message::LanguageSelected(item.mode));
        let theme = toggle_group(&self.view.themes)
            .variant(toggle_group::Variant::Outline)
            .size(iced_cube::primitives::toggle::Size::Sm)
            .on_event(Message::ThemeChanged);
        column![
            text(self.tr("language")).size(14),
            language,
            text(self.tr("theme")).size(14),
            theme,
        ]
        .spacing(4)
        .into()
    }

    fn settings_panel(&self) -> Element<'_, Message> {
        let binding = input(self.tr("toggle_hint"), &self.hotkey_setting)
            .id("toggle-binding")
            .on_input(Message::HotKeyInput)
            .on_submit(Message::SaveHotKey)
            .shortcuts(
                Shortcuts::none().with(iced_cube::primitives::input::Shortcut::EscapeUnfocus),
            );
        let foreground = input(self.tr("foreground_hint"), &self.foreground_hotkey_setting)
            .id("foreground-binding")
            .on_input(Message::ForegroundHotKeyInput)
            .on_submit(Message::SaveForegroundHotKey)
            .shortcuts(
                Shortcuts::none().with(iced_cube::primitives::input::Shortcut::EscapeUnfocus),
            );
        let hide_foreground = input(
            self.tr("hide_foreground_hint"),
            &self.hide_foreground_hotkey_setting,
        )
        .id("hide-foreground-binding")
        .on_input(Message::HideForegroundHotKeyInput)
        .on_submit(Message::SaveHideForegroundHotKey)
        .shortcuts(Shortcuts::none().with(iced_cube::primitives::input::Shortcut::EscapeUnfocus));
        let ignore = input(
            "program:editor.exe; title:secret; window:app.exe|title",
            &self.ignore_input,
        )
        .id("ignore-rules")
        .on_input(Message::IgnoreInput)
        .on_submit(Message::SaveIgnoreRules)
        .shortcuts(Shortcuts::none().with(iced_cube::primitives::input::Shortcut::EscapeUnfocus));
        let mut ignore_rows = column![].spacing(4);
        if self.ignore_rules.is_empty() {
            ignore_rows = ignore_rows.push(text(self.tr("ignore_empty")).size(11));
        } else {
            for rule in &self.ignore_rules {
                ignore_rows = ignore_rows.push(
                    row![
                        text(format!("• {}", rule.storage()))
                            .size(11)
                            .width(Length::Fill),
                        button(self.tr("ignore_remove"))
                            .size(Size::Sm)
                            .variant(Variant::Outline)
                            .on_press(Message::RemoveIgnoreRule(rule.clone())),
                    ]
                    .spacing(4)
                    .align_y(Alignment::Center),
                );
            }
        }
        let privacy = |mode, label| {
            iced::widget::radio(
                self.tr(label),
                mode,
                Some(self.privacy_mode),
                Message::PrivacySelected,
            )
            .size(15)
            .text_size(13)
            .spacing(6)
        };
        let header = row![
            text(self.tr("settings_center"))
                .size(15)
                .width(Length::Fill),
            button(self.tr("back"))
                .size(Size::Sm)
                .variant(Variant::Outline)
                .on_press(Message::SettingsSection(None))
        ]
        .align_y(Alignment::Center);
        let settings = column![
            self.appearance_settings(),
            iced_cube::separator(),
            text(self.tr("toggle_hotkey")),
            binding,
            action(self.tr("save_hotkey")).on_press(Message::SaveHotKey),
            text(self.tr("foreground_hotkey")),
            foreground,
            action(self.tr("save_foreground_hotkey")).on_press(Message::SaveForegroundHotKey),
            text(self.tr("hide_foreground")),
            hide_foreground,
            action(self.tr("save_hide_foreground_hotkey"))
                .on_press(Message::SaveHideForegroundHotKey),
            switch(self.startup_mode == crate::settings::StartupMode::Auto)
                .label(if self.startup_mode == crate::settings::StartupMode::Auto {
                    self.tr("autostart_on")
                } else {
                    self.tr("autostart_off")
                })
                .on_toggle(|_| Message::ToggleStartup),
            self.close_action_choices(),
            action(self.tr("check_update"))
                .on_press_maybe((!self.update_checking).then_some(Message::CheckUpdate)),
            text(
                self.tr("current_version")
                    .replace("{version}", crate::update_check::CURRENT_VERSION),
            )
            .size(11),
            text(self.tr("ignore_management")),
            ignore,
            action(self.tr("save_ignore_rules")).on_press(Message::SaveIgnoreRules),
            action(self.tr("clear_ignore_rules")).on_press(Message::ClearIgnoreRules),
            ignore_rows,
            text(self.tr("privacy_title")),
            privacy(PrivacyMode::Normal, "privacy_normal"),
            privacy(PrivacyMode::Glass, "privacy_glass"),
            privacy(PrivacyMode::Hidden, "privacy_hidden"),
            text(self.tr("privacy_hint")).size(12).width(Length::Fill),
            text(self.tr("view_prefs")),
            action(self.thumbnail_tool().0)
                .on_press(Message::ThumbnailModeSelected(self.thumbnail_tool().1)),
            action(self.direction_tool().0).on_press(Message::Direction(self.direction_tool().1)),
            iced_cube::separator(),
            action(self.tr("restore_defaults"))
                .variant(Variant::Destructive)
                .on_press(Message::RestoreDefaults),
        ]
        .spacing(8);
        column![header, side_scroll(settings)]
            .spacing(6)
            .width(220)
            .height(Length::Fill)
            .into()
    }

    fn thumbnail_tool(&self) -> (&'static str, ThumbnailMode) {
        match self.thumb {
            ThumbnailMode::Large => (self.tr("thumb_large"), ThumbnailMode::Small),
            ThumbnailMode::Small => (self.tr("thumb_small"), ThumbnailMode::Compact),
            ThumbnailMode::Compact => (self.tr("thumb_compact"), ThumbnailMode::Large),
        }
    }

    fn direction_tool(&self) -> (&'static str, LayoutDirection) {
        match self.direction {
            LayoutDirection::Auto => (self.tr("direction_auto"), LayoutDirection::Portrait),
            LayoutDirection::Portrait => (self.tr("direction_portrait"), LayoutDirection::Auto),
        }
    }

    pub(super) fn toolbar(&self) -> Element<'_, Message> {
        let view_switch = toggle_group(&self.view.group)
            .variant(toggle_group::Variant::Outline)
            .height(32.)
            .on_event(Message::ViewChanged);
        let (label, message) = match self.view.mode() {
            ViewMode::List => {
                let (label, next) = self.thumbnail_tool();
                (label, Message::ThumbnailMode(next))
            }
            ViewMode::Layout => {
                let (label, next) = self.direction_tool();
                (label, Message::Direction(next))
            }
        };
        let tool = button(label)
            .size(Size::Sm)
            .variant(Variant::Outline)
            .on_press(message);
        let search = input(self.tr("search"), &self.query)
            .id(shortcuts::SEARCH)
            .size(iced_cube::primitives::input::Size::Sm)
            .shortcuts(
                Shortcuts::none().with(iced_cube::primitives::input::Shortcut::EscapeUnfocus),
            )
            .on_submit(Message::SearchSubmitted)
            .on_input(Message::Query)
            .clearable(Message::Query(String::new()))
            .width(176);
        let topmost = switch(self.manager_topmost)
            .label(self.tr("always_on_top"))
            .on_toggle(|_| Message::ToggleManagerTopmost);
        let trigger = button(self.tr("layout_templates_short"))
            .size(Size::Sm)
            .variant(Variant::Outline)
            .on_press_maybe(self.template_target().map(|_| Message::TemplateMenuToggle));
        let hidden_icon: Element<'_, Message> = iced_cube::icon::icon(lucide!(EyeOff), 16.0).into();
        let hidden = iced::widget::button(
            row![hidden_icon, text(self.hidden.len())]
                .spacing(3)
                .align_y(Alignment::Center),
        )
        .padding([5, 7])
        .style(iced::widget::button::secondary)
        .on_press(Message::ShowHiddenPanel(!self.hidden_panel));
        let tools = container(
            toolbar::toolbar(&self.view.tools)
                .edge(false)
                .on_event(Message::Tool),
        )
        .width(116);
        row![
            view_switch,
            // Reserve a fixed slot so search stays put. Let the button fit
            // its label so tiny-skia repaints its whole border on a resize.
            container(tool)
                .width(88)
                .padding(iced::Padding::ZERO.right(4)),
            search,
            topmost,
            self.template_menu.view(trigger),
            hidden,
            tools
        ]
        .spacing(6)
        .align_y(Alignment::Center)
        .wrap()
        .into()
    }

    fn offscreen_panel_view(&self) -> Element<'_, Message> {
        let mut content = column![].spacing(6);
        let header = row![
            text(self.tr("offscreen_title"))
                .size(15)
                .width(Length::Fill),
            button(self.tr("back"))
                .size(Size::Sm)
                .variant(Variant::Outline)
                .on_press(Message::ShowOffscreenPanel(false))
        ]
        .align_y(Alignment::Center);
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
                    iced::widget::button(column![
                        text(truncate_title(&win.title, 24)).size(12),
                        text(&win.program).size(11),
                    ])
                    .on_press(Message::Run(win.target(), Command::RecoverOffscreen))
                    .width(Length::Fill),
                );
            }
        }
        column![header, side_scroll(content)]
            .spacing(6)
            .width(220)
            .height(Length::Fill)
            .into()
    }

    fn hidden_panel_view(&self) -> Element<'_, Message> {
        let entries = self.hidden_entries();
        let header = row![
            text(format!("{} ({})", self.tr("hidden_title"), entries.len()))
                .size(15)
                .width(Length::Fill),
            button(self.tr("back"))
                .size(Size::Sm)
                .variant(Variant::Outline)
                .on_press(Message::ShowHiddenPanel(false))
        ]
        .align_y(Alignment::Center);
        let mut content = column![].spacing(6);
        if entries.is_empty() {
            content = content.push(text(self.tr("hidden_empty")).size(12));
        } else {
            if self.privacy_mode != crate::settings::PrivacyMode::Normal {
                content = content.push(text(self.tr("hidden_privacy")).size(11));
            }
            let restore_all = button(self.tr("hidden_restore_all"))
                .size(Size::Sm)
                .on_press(Message::HiddenRestoreAll)
                .width(Length::Fill);
            content = content.push(restore_all);
            let selected = self.hidden_selected_count();
            if selected > 0 {
                content = content.push(
                    button(
                        self.tr("hidden_restore_selected")
                            .replace("{count}", &selected.to_string()),
                    )
                    .size(Size::Sm)
                    .on_press(Message::HiddenRestoreSelected)
                    .width(Length::Fill),
                );
                let mut screen_buttons = Vec::new();
                for index in 0..self.screens.len() {
                    screen_buttons.push(
                        button(format!(
                            "{} {}",
                            self.tr("hidden_restore_screen"),
                            index + 1
                        ))
                        .size(Size::Sm)
                        .variant(Variant::Outline)
                        .on_press(Message::HiddenRestoreSelectedToScreen(index))
                        .into(),
                    );
                }
                if !screen_buttons.is_empty() {
                    content = content.push(text(self.tr("hidden_restore_selected")).size(11));
                    content = content.push(row(screen_buttons).spacing(2).wrap());
                }
            }
            let mut all_screen_buttons = Vec::new();
            for index in 0..self.screens.len() {
                all_screen_buttons.push(
                    button(format!(
                        "{} {}",
                        self.tr("hidden_restore_screen"),
                        index + 1
                    ))
                    .size(Size::Sm)
                    .variant(Variant::Outline)
                    .on_press(Message::HiddenRestoreAllToScreen(index))
                    .into(),
                );
            }
            if !all_screen_buttons.is_empty() {
                content = content.push(text(self.tr("hidden_restore_all")).size(11));
                content = content.push(row(all_screen_buttons).spacing(2).wrap());
            }
            for entry in &entries {
                let icon = win32::window_icon(entry.hwnd, win32::ICON_SIZE).map(|pixels| {
                    iced::widget::image(iced::widget::image::Handle::from_rgba(
                        win32::ICON_SIZE as u32,
                        win32::ICON_SIZE as u32,
                        pixels,
                    ))
                    .width(24)
                    .height(24)
                });
                let mut row_content = row![]
                    .spacing(6)
                    .align_y(Alignment::Center)
                    .width(Length::Fill);
                if let Some(icon) = icon {
                    row_content = row_content.push(icon);
                }
                row_content = row_content.push(
                    column![
                        text(truncate_title(&self.hidden_title(entry), 20)).size(12),
                        text(
                            self.tr("hidden_original_screen")
                                .replace("{screen}", &(entry.screen_index + 1).to_string())
                        )
                        .size(10),
                    ]
                    .spacing(2)
                    .width(Length::Fill),
                );
                let selected = self.hidden_is_selected(entry.hwnd);
                let palette = self.palette();
                let card = container(row_content).padding(8).width(Length::Fill).style(
                    move |theme: &iced::Theme| {
                        let mut style = container::rounded_box(theme);
                        if selected {
                            style.background = Some(palette.selected_bg.into());
                            style.border = iced::Border {
                                color: palette.selected_border,
                                width: 2.0,
                                radius: 4.0.into(),
                            };
                        }
                        style
                    },
                );
                let card = iced::widget::mouse_area(card)
                    .interaction(iced::mouse::Interaction::Pointer)
                    .on_press(Message::HiddenPress(
                        entry.hwnd,
                        self.control_pressed || self.shift_pressed,
                    ))
                    .on_double_click(Message::HiddenDoubleClick(entry.hwnd));
                content = content.push(card);
                content = content.push(
                    row![
                        button(self.tr("hidden_restore"))
                            .size(Size::Sm)
                            .variant(Variant::Outline)
                            .on_press(Message::HiddenRestore(entry.hwnd, false)),
                        button(self.tr("hidden_restore_active"))
                            .size(Size::Sm)
                            .variant(Variant::Outline)
                            .on_press(Message::HiddenRestore(entry.hwnd, true)),
                    ]
                    .spacing(2)
                    .wrap(),
                );
                let mut screens_row = Vec::new();
                for index in 0..self.screens.len() {
                    screens_row.push(
                        button(format!("{}", index + 1))
                            .size(Size::Sm)
                            .variant(Variant::Outline)
                            .on_press(Message::HiddenRestoreToScreen(entry.hwnd, index))
                            .into(),
                    );
                }
                if !screens_row.is_empty() {
                    content = content.push(row(screens_row).spacing(2).wrap());
                }
            }
        }
        let list = scrollable(
            content
                .padding(iced::Padding::ZERO.right(14))
                .width(Length::Fill),
        )
        .id("hidden-panel-scroll")
        .height(Length::Fill);
        let panel = container(column![header, list].spacing(6))
            .id("hidden-panel")
            .padding(10)
            .width(360)
            .max_height(560)
            .style(container::bordered_box);
        container(panel)
            .padding(8)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::End)
            .align_y(Alignment::Start)
            .into()
    }
}
