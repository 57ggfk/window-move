use super::commands::{action_label, Command, ACTIONS};
use super::{shortcuts, App, Message, ThumbnailMode, ViewMode};
use crate::layout::LayoutDirection;
use crate::templates::LayoutTemplate;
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
        .height(Length::Fill),
    )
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
        let content: Element<'_, Message> = row![main, side].spacing(8).width(Length::Fill).into();
        let status = if !self.status.is_empty() {
            text(&self.status)
        } else if self.hotkey_errors.iter().any(|error| !error.is_empty()) {
            text(self.hotkey_errors.join(" ").trim().to_owned())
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
        let status_bar = row![
            container(
                scrollable(container(status.size(13)).padding(iced::Padding::ZERO.right(14)))
                    .height(Length::Shrink)
            )
            .max_height(52)
            .width(Length::Fill),
            undo
        ]
        .spacing(8)
        .align_y(Alignment::Center);
        let view = column![toolbar, content, status_bar].padding(8).spacing(6);
        self.route_input(view.into())
    }

    fn side_panel(&self) -> Element<'_, Message> {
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
        menu = menu.push(text(self.tr("quick_arrange")).size(12));
        for template in LayoutTemplate::ALL
            .iter()
            .filter(|template| template.is_arrangement())
        {
            menu = menu.push(
                action(self.tr(template.label_key()))
                    .on_press(Message::Run(target, Command::Template(*template)))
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
                action(action_label(label))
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
        panel =
            panel.push(action(self.tr("batch_save_layout")).on_press(Message::SaveLayoutPreview));
        panel = panel
            .push(action(self.tr("batch_restore_layout")).on_press(Message::RestoreLayoutPreview));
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

    fn settings_panel(&self) -> Element<'_, Message> {
        let binding = input("如 ctrl+alt+space 或 off", &self.hotkey_setting)
            .id("toggle-binding")
            .on_input(Message::HotKeyInput)
            .on_submit(Message::SaveHotKey)
            .shortcuts(
                Shortcuts::none().with(iced_cube::primitives::input::Shortcut::EscapeUnfocus),
            );
        let foreground = input("如 ctrl+alt+m 或 off", &self.foreground_hotkey_setting)
            .id("foreground-binding")
            .on_input(Message::ForegroundHotKeyInput)
            .on_submit(Message::SaveForegroundHotKey)
            .shortcuts(
                Shortcuts::none().with(iced_cube::primitives::input::Shortcut::EscapeUnfocus),
            );
        let exclusion = input("program:notepad.exe; title:secret", &self.exclusion_input)
            .id("exclusion-rules")
            .on_input(Message::ExclusionInput)
            .on_submit(Message::SaveExclusionRules)
            .shortcuts(
                Shortcuts::none().with(iced_cube::primitives::input::Shortcut::EscapeUnfocus),
            );
        use crate::settings::{LanguageMode, PrivacyMode, ThemeMode};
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
        let (language, next_language) = match self.language_mode {
            LanguageMode::System => (self.tr("system_default"), LanguageMode::SimplifiedChinese),
            LanguageMode::SimplifiedChinese => ("简体中文", LanguageMode::TraditionalChinese),
            LanguageMode::TraditionalChinese => ("繁體中文", LanguageMode::English),
            LanguageMode::English => ("English", LanguageMode::System),
        };
        let (theme, next_theme) = match self.theme_mode {
            ThemeMode::System => (self.tr("system_default"), ThemeMode::Light),
            ThemeMode::Light => (self.tr("light_theme"), ThemeMode::Dark),
            ThemeMode::Dark => (self.tr("dark_theme"), ThemeMode::System),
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
            text(self.tr("toggle_hotkey")),
            binding,
            action(self.tr("save_hotkey")).on_press(Message::SaveHotKey),
            text(self.tr("foreground_hotkey")),
            foreground,
            action(self.tr("save_foreground_hotkey")).on_press(Message::SaveForegroundHotKey),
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
            text(self.tr("exclusion_rules")),
            exclusion,
            action(self.tr("save_exclusion_rules")).on_press(Message::SaveExclusionRules),
            action(self.tr("clear_exclusion_rules")).on_press(Message::ClearExclusionRules),
            text(self.tr("privacy_title")),
            privacy(PrivacyMode::Normal, "privacy_normal"),
            privacy(PrivacyMode::Glass, "privacy_glass"),
            privacy(PrivacyMode::Hidden, "privacy_hidden"),
            text(self.tr("privacy_hint")).size(12).width(Length::Fill),
            text(self.tr("view_prefs")),
            action(self.thumbnail_tool().0)
                .on_press(Message::ThumbnailModeSelected(self.thumbnail_tool().1)),
            action(self.direction_tool().0).on_press(Message::Direction(self.direction_tool().1)),
            action(self.tr("language").replace("{value}", language))
                .on_press(Message::LanguageSelected(next_language)),
            action(self.tr("theme").replace("{value}", theme))
                .on_press(Message::ThemeModeSelected(next_theme)),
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
            LayoutDirection::Auto => ("自动", LayoutDirection::Portrait),
            LayoutDirection::Portrait => ("竖向", LayoutDirection::Auto),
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
            .width(84)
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
        let trigger = button(self.tr("layout_templates"))
            .size(Size::Sm)
            .variant(Variant::Outline)
            .on_press_maybe(self.template_target().map(|_| Message::TemplateMenuToggle));
        let tools = container(
            toolbar::toolbar(&self.view.tools)
                .edge(false)
                .on_event(Message::Tool),
        )
        .width(116);
        row![
            view_switch,
            // Keep the rounded search border outside the changed button's
            // tiny-skia damage rectangle when cycling views or thumbnails.
            container(tool).padding(iced::Padding::ZERO.right(4)),
            search,
            topmost,
            self.template_menu.view(trigger),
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
}
