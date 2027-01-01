use super::arrange::Choice;
use super::commands::{Command, ACTIONS};
use super::hidden::Focus;
use super::menu::LayoutScope;
use super::{shortcuts, App, Message, ThumbnailMode, ViewMode};
use crate::layout::LayoutDirection;
use crate::settings::{LanguageMode, PrivacyMode};
use crate::templates::{ArrangeMode, ArrangeSkipReason};
use iced::widget::{column, container, row, scrollable, slider, text, Column};
use iced::{Alignment, Element, Length};
use iced_cube::primitives::{
    button::{Size, Variant},
    input::Shortcuts,
};
use iced_cube::toggle_group::{self, toggle_group};
use iced_cube::{button, input, lucide, switch, toolbar, tooltip};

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
    side_list(content, shortcuts::SIDEBAR)
}

fn side_list<'a>(content: Column<'a, Message>, id: &'static str) -> Element<'a, Message> {
    container(
        scrollable(
            content
                .padding(iced::Padding::ZERO.right(14))
                .width(Length::Fill),
        )
        .id(id)
        .height(Length::Fill),
    )
    .id("side-panel")
    .padding(8)
    .width(220)
    .height(Length::Fill)
    .style(container::bordered_box)
    .into()
}

fn side_page<'a>(
    title: &'static str,
    back: impl Into<Element<'a, Message>>,
    body: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    let header =
        row![text(title).size(15).width(Length::Fill), back.into()].align_y(Alignment::Center);
    column![header, body.into()]
        .spacing(6)
        .width(220)
        .height(Length::Fill)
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
            None if self.hidden_panel => self.hidden_panel_view(),
            None if self.offscreen_panel => self.offscreen_panel_view(),
            None => self.side_panel(),
        };
        let content = row![main, side].spacing(8).width(Length::Fill);
        let status = if let Some(message) = self.hidden_error_message() {
            text(message)
        } else if !self.status.is_empty() {
            text(&self.status)
        } else if self.recording.is_some() {
            text(self.tr("hotkey_help"))
        } else if self.hotkey_errors.iter().any(Option::is_some) {
            let warnings = super::recorder::Action::ALL
                .into_iter()
                .filter_map(|action| {
                    let index = action as usize;
                    let error = self.hotkey_errors[index].as_ref()?;
                    Some(format!(
                        "{} {} · {} ({})",
                        self.tr(action.label()),
                        self.hotkey_label(self.configured[index]),
                        self.tr("hotkey_unavailable"),
                        crate::i18n::errors::describe(self.language, error)
                    ))
                })
                .collect::<Vec<_>>();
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
        // A single maximized window waits for confirmation in the same panel.
        if self.batch_preview().is_some() {
            return self.batch_preview_panel(self.batch_preview().expect("preview checked above"));
        }
        if self.is_batch_selection() {
            return self.batch_panel();
        }
        let Some(win) = self.action_window() else {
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
        menu = self.layout_actions(menu, LayoutScope::Window(target));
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

    fn layout_actions<'a>(
        &self,
        mut panel: Column<'a, Message>,
        scope: LayoutScope,
    ) -> Column<'a, Message> {
        for (_, label, templates) in scope.groups() {
            panel = panel.push(text(self.tr(label)).size(12));
            for &template in templates {
                panel = panel
                    .push(action(self.tr(template.label_key())).on_press(scope.message(template)));
            }
        }
        panel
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
        panel = self.layout_actions(panel, LayoutScope::Selected);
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
                let mut line = format!(
                    "{} · {title}",
                    self.tr("batch_preview_screen")
                        .replace("{screen}", &(win.screen + 1).to_string())
                );
                line.push_str(&format!(
                    "\n{}",
                    self.tr("batch_preview_rect")
                        .replace("{left}", &win.rect.left.to_string())
                        .replace("{top}", &win.rect.top.to_string())
                        .replace("{width}", &win.rect.width().to_string())
                        .replace("{height}", &win.rect.height().to_string())
                ));
                if win.restores_maximized {
                    line.push_str(&format!("\n{}", self.tr("template_will_restore")));
                }
                line
            } else {
                format!("• {title}")
            };
            panel = panel.push(text(label).size(12).wrapping(text::Wrapping::WordOrGlyph));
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
                panel = panel.push(
                    text(format!(
                        "{} · {}",
                        truncate_title(&item.title, 22),
                        self.tr(item.reason.label_key())
                    ))
                    .size(11)
                    .wrapping(text::Wrapping::WordOrGlyph),
                );
            }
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
        let confirm_enabled = !preview.windows.is_empty() && !unresolved_blocks;
        let confirm = button(self.tr("batch_confirm"))
            .size(Size::Sm)
            .on_press_maybe(confirm_enabled.then_some(Message::ConfirmBatch));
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

    pub(super) fn arrange_heading(&self, preview: &crate::templates::ArrangePlan) -> String {
        let key = match preview.mode {
            ArrangeMode::CurrentScreen => "arrange_preview_current",
            ArrangeMode::Selected => "arrange_preview_selected",
        };
        self.tr(key)
            .replace("{template}", self.tr(preview.template.label_key()))
    }

    fn arrange_preview_panel(
        &self,
        preview: &crate::templates::ArrangePlan,
    ) -> Element<'_, Message> {
        let heading = self.arrange_heading(preview);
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
        let mut choices = column![].spacing(2);
        for choice in Choice::ALL {
            let focused = !self.blurred && self.arrange_focus == Some(choice);
            let color = self.palette().selected_border;
            let checkbox = iced::widget::checkbox(choice.checked(preview))
                .label(self.tr(choice.label()))
                .size(15)
                .text_size(12)
                .spacing(6)
                .on_toggle(move |_| Message::ArrangeToggle(choice));
            choices = choices.push(
                container(checkbox)
                    .id(format!("arrange-{}", choice.id()))
                    .padding(3)
                    .width(Length::Fill)
                    .style(move |_| container::Style {
                        border: iced::Border {
                            color,
                            width: if focused { 1. } else { 0. },
                            radius: 4.0.into(),
                        },
                        ..Default::default()
                    }),
            );
        }
        panel = panel.push(container(choices).id("arrange-options"));
        let area = crate::templates::work_area(&preview.destination);
        if preview
            .rects
            .iter()
            .any(|rect| rect.right > area.right || rect.bottom > area.bottom)
        {
            panel = panel.push(text(self.tr("arrange_overflow_hint")).size(11));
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
        let confirm = button(self.tr("batch_confirm"))
            .size(Size::Sm)
            .on_press_maybe(preview.blocked.is_none().then_some(Message::ConfirmArrange));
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
        use super::recorder::Action;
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
        let back = button(self.tr("back"))
            .size(Size::Sm)
            .variant(Variant::Outline)
            .on_press(Message::SettingsSection(None));
        let blur_row = column![
            row![
                text(self.tr("glass_blur")).size(13).width(Length::Fill),
                text(self.glass_blur.to_string()).size(13),
            ]
            .align_y(Alignment::Center),
            slider(
                crate::win32::GLASS_BLUR_MIN..=crate::win32::GLASS_BLUR_MAX,
                self.glass_blur,
                Message::GlassBlurChanged,
            )
            .step(1u32)
            .on_release(Message::GlassBlurReleased)
            .width(Length::Fill),
            text(self.tr("glass_blur_hint"))
                .size(11)
                .width(Length::Fill),
        ]
        .spacing(4);
        let settings = column![
            self.appearance_settings(),
            iced_cube::separator(),
            self.hotkey_row(Action::Toggle),
            self.hotkey_row(Action::Move),
            self.hotkey_row(Action::Hide),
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
            blur_row,
            text(self.tr("view_prefs")),
            column![
                switch(!self.show_cross_screen_drag_thumbnail)
                    .label(self.tr("hide_drag_thumbnail"))
                    .on_toggle(|_| Message::ToggleDragThumbnail),
                text(self.tr("hide_drag_thumbnail_hint"))
                    .size(11)
                    .width(Length::Fill),
            ]
            .spacing(4),
            action(self.thumbnail_tool().0)
                .on_press(Message::ThumbnailModeSelected(self.thumbnail_tool().1)),
            action(self.direction_tool().0).on_press(Message::Direction(self.direction_tool().1)),
            iced_cube::separator(),
            action(self.tr("restore_defaults"))
                .variant(Variant::Destructive)
                .on_press(Message::RestoreDefaults),
        ]
        .spacing(8);
        side_page(self.tr("settings_center"), back, side_scroll(settings))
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
        let hidden = tooltip::tooltip(
            button(self.hidden.active_count().to_string())
                .icon(lucide!(EyeOff))
                .size(Size::Sm)
                .variant(Variant::Ghost)
                .on_press(Message::ShowHiddenPanel(!self.hidden_panel)),
            self.hidden_trigger_label(),
        )
        .position(tooltip::Position::Bottom);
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
        let back = button(self.tr("back"))
            .size(Size::Sm)
            .variant(Variant::Outline)
            .on_press(Message::ShowOffscreenPanel(false));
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
        side_page(self.tr("offscreen_title"), back, side_scroll(content))
    }

    fn hidden_button(
        &self,
        focus: Focus,
        key: &'static str,
        action: Option<Message>,
    ) -> Element<'_, Message> {
        // The English labels need different widths in the 220px sidebar.
        let width = match focus {
            Focus::Selected => Length::FillPortion(3),
            Focus::All => Length::FillPortion(2),
            _ => Length::Shrink,
        };
        let variant = if focus == Focus::Selected {
            Variant::Primary
        } else {
            Variant::Outline
        };
        let label = text(self.tr(key)).size(13).wrapping(text::Wrapping::None);
        let button = iced::widget::button(
            container(label)
                .center_x(width)
                .center_y(Size::Sm.metrics().height),
        )
        .padding([0, if focus == Focus::Back { 12 } else { 3 }])
        .style(move |theme, status| {
            button::style(&iced_cube::theme::Tokens::of(theme), variant, status)
        })
        .on_press_maybe(action)
        .width(width);
        let focused = !self.blurred && self.hidden_focus == focus;
        let color = self.palette().selected_border;
        container(button)
            .id(key)
            .padding(2)
            .width(width)
            .style(move |_| container::Style {
                border: iced::Border {
                    color,
                    width: if focused { 2. } else { 0. },
                    radius: 6.0.into(),
                },
                ..Default::default()
            })
            .into()
    }

    fn hidden_panel_view(&self) -> Element<'_, Message> {
        let count = self.hidden.active_count();
        let back = self.hidden_button(Focus::Back, "back", Some(Message::ShowHiddenPanel(false)));
        let actions = row![
            self.hidden_button(
                Focus::Selected,
                "hidden_restore_selected",
                (!self.hidden_selected.is_empty()).then_some(Message::HiddenRestoreSelected)
            ),
            self.hidden_button(
                Focus::All,
                "hidden_restore_all",
                (count > 0).then_some(Message::HiddenRestoreAll)
            ),
        ]
        .spacing(4);
        let mut rows = column![].spacing(3).width(Length::Fill);
        if count == 0 {
            rows = rows.push(container(text(self.tr("hidden_empty")).size(13)).padding(8));
        }
        for entry in self.hidden.active() {
            let id = entry.id();
            let selected = self.hidden_selected.contains(&id);
            let focused = !self.blurred && self.hidden_focus == Focus::Row(id);
            let fallback = super::preview::fallback_icon();
            let icon: Element<'_, Message> =
                match self.hidden_icons.get(&id).and_then(Option::as_ref) {
                    Some(handle) => iced::widget::image(handle.clone())
                        .width(22)
                        .height(22)
                        .into(),
                    None => iced::widget::svg(fallback.clone())
                        .width(22)
                        .height(22)
                        .into(),
                };
            let content = row![
                iced::widget::checkbox(selected)
                    .size(17)
                    .on_toggle(move |_| Message::HiddenPress(id)),
                icon,
                text(self.hidden_title(entry))
                    .width(Length::Fill)
                    .size(13)
                    .wrapping(text::Wrapping::None),
            ]
            .align_y(Alignment::Center)
            .spacing(9);
            let palette = self.palette();
            let card = container(content)
                .id(shortcuts::hidden_row_id(entry.hwnd))
                .padding(8)
                .width(Length::Fill)
                .clip(true)
                .style(move |theme: &iced::Theme| {
                    let mut style = container::rounded_box(theme);
                    if selected {
                        style.background = Some(palette.selected_bg.into());
                    }
                    if focused {
                        style.border = iced::Border {
                            color: palette.selected_border,
                            width: 2.,
                            radius: 5.0.into(),
                        };
                    }
                    style
                });
            rows = rows.push(
                iced::widget::mouse_area(card)
                    .interaction(iced::mouse::Interaction::Pointer)
                    .on_press(Message::HiddenPress(id)),
            );
        }
        let body = column![
            text(self.hidden_selection_label()).size(12),
            actions,
            side_list(rows, shortcuts::HIDDEN_LIST)
        ]
        .spacing(4);
        container(side_page(self.tr("hidden_title"), back, body))
            .id("hidden-panel")
            .into()
    }
}
