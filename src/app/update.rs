use super::commands::Command;
use super::{system_theme::SystemThemeMessage, App, Message, ViewMode};
use crate::global_hotkey::{HIDE_FOREGROUND_ID, MOVE_FOREGROUND_ID, TOGGLE_ID};
use crate::model::WindowTarget;
use crate::settings::{self, Settings, ThumbnailMode as SavedThumbnailMode};
use iced::{Size, Task};

impl App {
    pub(super) fn update(&mut self, message: Message) -> Task<Message> {
        // The previous desktop subscription and the widget tree can still have
        // queued messages after the manager has been hidden.
        if self.hidden()
            && !matches!(
                message,
                Message::Tray(_)
                    | Message::GlobalHotKey(_)
                    | Message::SystemThemeChanged(_)
                    | Message::UpdateChecked(_)
                    | Message::DisplayScale(_)
                    | Message::CloseRequested
                    | Message::ManagerCloseRequested
            )
        {
            return Task::none();
        }
        if self.drag.as_ref().is_some_and(|drag| drag.minimized)
            && matches!(
                message,
                Message::Query(_)
                    | Message::LayoutResized(_)
                    | Message::DisplayScale(_)
                    | Message::Direction(_)
                    | Message::Menu(..)
                    | Message::Composing(true)
            )
        {
            self.drag = None;
        }
        if matches!(
            message,
            Message::Blur
                | Message::ControlPressed(true)
                | Message::ViewChanged(_)
                | Message::Menu(..)
                | Message::TemplateMenuToggle
                | Message::Query(_)
                | Message::Shortcut(_)
                | Message::Refresh
                | Message::DragEnd
                | Message::ListDragEnd
                | Message::ListRangeSelect(..)
                | Message::ListDropTarget(_)
                | Message::LayoutScroll(_)
                | Message::StripScroll(..)
                | Message::LayoutResized(_)
                | Message::Tool(_)
                | Message::Run(..)
        ) {
            self.last_click = None;
        }
        if self.template_menu.state.is_open()
            && matches!(
                message,
                Message::ViewChanged(_)
                    | Message::LanguageSelected(_)
                    | Message::RestoreDefaults
                    | Message::Refresh
                    | Message::DesktopScreensChanged(_)
                    | Message::DesktopWindowListChanged
                    | Message::SettingsSection(_)
                    | Message::ShowOffscreenPanel(_)
                    | Message::DisplayScale(_)
            )
        {
            self.template_menu.cancel();
        }
        match message {
            Message::Shortcut(key) => {
                return self.handle_shortcut(key, crate::win32::manager_focused())
            }
            Message::ControlPressed(pressed) => self.control_pressed = pressed,
            Message::ShiftPressed(pressed) => self.shift_pressed = pressed,
            Message::Composing(active) => {
                if active && !self.composing && self.menu.state.is_open() {
                    // Keep the panel visible, but retire pre-composition commands.
                    self.menu.generation += 1;
                }
                if active && !self.composing && self.template_menu.state.is_open() {
                    self.template_menu.cancel();
                }
                self.composing = active;
            }
            Message::Focus => self.blurred = false,
            Message::Blur => {
                self.blurred = true;
                self.composing = false;
                self.control_pressed = false;
                self.shift_pressed = false;
                self.menu.cancel();
                self.template_menu.cancel();
                return self.drag_end();
            }
            Message::SearchSubmitted => {}
            Message::Tool(event) => {
                use super::view::{Section, Tool};
                if let Some(iced_cube::toolbar::Output::Activated(tool)) =
                    self.view.tools.update(event)
                {
                    let action = match tool {
                        Tool::Offscreen => Message::ShowOffscreenPanel(!self.offscreen_panel),
                        Tool::Settings => Message::SettingsSection(
                            self.settings.is_none().then_some(Section::ForegroundHotKey),
                        ),
                        Tool::Refresh => Message::Refresh,
                    };
                    return self.update(action);
                }
            }
            Message::Refresh => {
                self.refresh();
                self.previews.clear();
                return self.capture_previews();
            }
            Message::ListPress(hwnd) => self.list_press(hwnd),
            Message::ListRangeSelect(hwnd, shift, control) => {
                return self.select_with_modifiers(hwnd, shift, control)
            }
            Message::ListBounds(bounds) => self.list_bounds = bounds,
            Message::ListDragStart(hwnd, x, y) => self.list_drag_start(hwnd, x, y),
            Message::ListDragMove(x, y) => self.list_drag_move(x, y),
            Message::ListDragEnd => self.list_drag_end(),
            Message::ListDropTarget(screen) => return self.list_drop_target(screen),
            Message::GlobalHotKey(event) => return self.global_hotkey(event),
            Message::CloseRequested | Message::ManagerCloseRequested => {
                return self.close_manager()
            }
            Message::ManagerReady(hwnd) => return self.manager_ready(hwnd),
            Message::SystemThemeChanged(SystemThemeMessage::Changed) => {
                if self.view.theme() == crate::settings::ThemeMode::System {
                    self.system_dark = crate::win32::system_uses_dark();
                }
            }
            Message::ThemeChanged(event) => {
                self.menu.cancel();
                let mut themes = self.view.themes.clone();
                if themes.update(event).is_none() {
                    return Task::none();
                }
                let mut current = settings::load();
                current.theme = themes.selected_one().expect("a theme is required");
                if let Err(error) = settings::save(&current) {
                    self.status = self.failure("save_failed", &error);
                    return Task::none();
                }
                self.view.themes = themes;
                if current.theme == crate::settings::ThemeMode::System {
                    self.system_dark = crate::win32::system_uses_dark();
                }
                self.status = self.tr("theme_saved").into();
            }
            Message::HotKeyInput(value) => {
                self.menu.cancel();
                self.hotkey_setting = value;
            }
            Message::ForegroundHotKeyInput(value) => {
                self.menu.cancel();
                self.foreground_hotkey_setting = value;
            }
            Message::HideForegroundHotKeyInput(value) => {
                self.menu.cancel();
                self.hide_foreground_hotkey_setting = value;
            }
            Message::IgnoreInput(value) => {
                self.menu.cancel();
                self.ignore_input = value;
            }
            Message::SaveIgnoreRules => {
                self.menu.cancel();
                let mut current = settings::load();
                let rules = crate::ignore::parse_rules(&self.ignore_input);
                current.privacy_mode = self.privacy_mode;
                current.ignore_rules = crate::ignore::serialize_rules(&rules);
                if let Err(error) = settings::save(&current) {
                    self.status = self.failure("save_failed", &error);
                } else {
                    let task = self.save_ignore_settings(&current);
                    self.status = self
                        .tr("ignore_saved")
                        .replace("{count}", &self.ignore_rules.len().to_string());
                    return task;
                }
            }
            Message::ClearIgnoreRules => {
                self.menu.cancel();
                let mut current = settings::load();
                current.ignore_rules.clear();
                current.privacy_mode = self.privacy_mode;
                if let Err(error) = settings::save(&current) {
                    self.status = self.failure("save_failed", &error);
                } else {
                    let task = self.save_ignore_settings(&current);
                    self.status = self.tr("ignore_cleared").into();
                    return task;
                }
            }
            Message::RemoveIgnoreRule(rule) => {
                self.menu.cancel();
                let mut current = settings::load();
                let canonical = rule.storage();
                if let Some(index) = current
                    .ignore_rules
                    .iter()
                    .position(|item| item == &canonical)
                {
                    current.ignore_rules.remove(index);
                    current.privacy_mode = self.privacy_mode;
                    if let Err(error) = settings::save(&current) {
                        self.status = self.failure("save_failed", &error);
                    } else {
                        let count = current.ignore_rules.len();
                        let task = self.save_ignore_settings(&current);
                        self.status = self
                            .tr("ignore_removed")
                            .replace("{count}", &count.to_string());
                        return task;
                    }
                }
            }
            Message::PrivacySelected(mode) => {
                self.menu.cancel();
                let mut current = settings::load();
                current.privacy_mode = mode;
                self.privacy_mode = mode;
                self.sync_hidden_tray();
                let previews = self.capture_previews();
                self.status = match settings::save(&current) {
                    Ok(()) => self.tr("privacy_saved").into(),
                    Err(error) => self.failure("privacy_error", &error),
                };
                return previews;
            }
            Message::SaveHotKey => {
                self.menu.cancel();
                return self.save_global_hotkey(
                    TOGGLE_ID,
                    &self.hotkey_setting.clone(),
                    self.tr("toggle_hotkey"),
                );
            }
            Message::SaveForegroundHotKey => {
                self.menu.cancel();
                return self.save_global_hotkey(
                    MOVE_FOREGROUND_ID,
                    &self.foreground_hotkey_setting.clone(),
                    self.tr("foreground_hotkey"),
                );
            }
            Message::SaveHideForegroundHotKey => {
                self.menu.cancel();
                return self.save_global_hotkey(
                    HIDE_FOREGROUND_ID,
                    &self.hide_foreground_hotkey_setting.clone(),
                    self.tr("hide_foreground"),
                );
            }
            Message::SettingsSection(section) => {
                self.menu.cancel();
                self.offscreen_panel = false;
                self.hidden_panel = false;
                self.settings = section;
            }
            Message::ShowOffscreenPanel(open) => {
                self.menu.cancel();
                self.settings = None;
                self.hidden_panel = false;
                self.offscreen_panel = open;
            }
            Message::ReconcileHidden => self.reconcile_hidden(),
            Message::ShowHiddenPanel(open) => {
                self.menu.cancel();
                self.template_menu.cancel();
                self.settings = None;
                self.offscreen_panel = false;
                self.hidden_panel = open;
                if open {
                    self.reconcile_hidden();
                    self.hidden_selected.clear();
                }
            }
            Message::HiddenPress(id) => {
                if self.hidden.current(id).is_some() {
                    self.toggle_hidden_selection(
                        id.hwnd,
                        self.control_pressed || self.shift_pressed,
                    );
                }
            }
            Message::HiddenDoubleClick(id) => {
                return self.restore_hidden_ids(&[id], None, true);
            }
            Message::HiddenRestore(id, activate) => {
                return self.restore_hidden_ids(&[id], None, activate);
            }
            Message::HiddenRestoreSelected => {
                let targets = self.hidden_selected_targets();
                return self.hidden_restore(&targets, None, false);
            }
            Message::HiddenRestoreAll => {
                let targets = self
                    .hidden_entries()
                    .into_iter()
                    .map(|entry| entry.hwnd)
                    .collect::<Vec<_>>();
                return self.hidden_restore(&targets, None, false);
            }
            Message::HiddenRestoreToScreen(id, screen) => {
                return self.restore_hidden_ids(&[id], Some(screen), false);
            }
            Message::HiddenRestoreSelectedToScreen(screen) => {
                let targets = self.hidden_selected_targets();
                return self.hidden_restore(&targets, Some(screen), false);
            }
            Message::HiddenRestoreAllToScreen(screen) => {
                let targets = self
                    .hidden_entries()
                    .into_iter()
                    .map(|entry| entry.hwnd)
                    .collect::<Vec<_>>();
                return self.hidden_restore(&targets, Some(screen), false);
            }
            Message::UndoHidden => return self.undo_hidden(),
            Message::HideSelected => return self.hide_selected(),
            Message::ViewChanged(event) => {
                drop(self.drag_end());
                self.list_drag_end();
                self.menu.cancel();
                self.template_menu.cancel();
                if self.view.group.update(event).is_some() {
                    if self.view.mode() == ViewMode::Layout {
                        // Switching away drops the list's scrollable widget state.
                        self.list_scroll_y = 0.0;
                        self.reveal_strip_items();
                        return self.capture_previews();
                    }
                    // A layout with no viewport may have deferred all capture.
                    if self.thumb == super::ThumbnailMode::Compact
                        || self.layout_viewport.width <= 0.
                    {
                        return self.capture_previews();
                    }
                }
            }
            Message::ThumbnailMode(mode) | Message::ThumbnailModeSelected(mode) => {
                self.menu.cancel();
                self.thumb = mode;
                self.save_view_preferences();
                return self.capture_previews();
            }
            Message::LanguageSelected(mode) => {
                self.menu.cancel();
                let mut current = settings::load();
                current.language = mode;
                if let Err(error) = settings::save(&current) {
                    self.status = self.failure("save_failed", &error);
                } else {
                    self.apply_choices(mode, self.view.theme());
                    self.status = self.tr("language_saved").into();
                }
            }
            Message::CloseActionSelected(action) => self.set_close_action(action),
            Message::ToggleStartup => {
                self.menu.cancel();
                let enabled = self.startup_mode == crate::settings::StartupMode::Manual;
                if let Err(error) = crate::win32::set_autostart_enabled(enabled) {
                    self.status = self.failure("autostart_failed", &error);
                    return Task::none();
                }
                self.startup_mode = if enabled {
                    crate::settings::StartupMode::Auto
                } else {
                    crate::settings::StartupMode::Manual
                };
                let mut current = settings::load();
                current.startup = self.startup_mode;
                if let Err(error) = settings::save(&current) {
                    self.status = self.failure("autostart_save_failed", &error);
                } else {
                    self.status = self
                        .tr(if enabled {
                            "autostart_enabled"
                        } else {
                            "autostart_disabled"
                        })
                        .into();
                }
            }
            Message::CheckUpdate => return self.request_update_check(),
            Message::UpdateChecked(outcome) => {
                self.update_checking = false;
                self.status = self.update_status_text(&outcome);
            }
            Message::Tray(event) => return self.tray_event(event),
            Message::RestoreDefaults => {
                self.menu.cancel();
                let defaults = Settings {
                    tray_hint_shown: self.tray_hint_shown,
                    ..Settings::default()
                };
                if let Err(error) = self.hotkeys.replace(
                    defaults.toggle,
                    defaults.move_foreground,
                    defaults.hide_foreground,
                    || {
                        crate::win32::set_autostart_enabled(false)?;
                        settings::save(&defaults)
                    },
                ) {
                    self.status = self.failure("reset_failed", &error);
                    return Task::none();
                }
                return self.apply_defaults(&defaults);
            }
            Message::ListScrolled(y) => {
                // iced also reports the initial viewport and changes in its size.
                if self.list_scroll_y != y {
                    self.last_click = None;
                    self.list_scroll_y = y;
                    self.menu.cancel();
                    self.template_menu.cancel();
                }
            }
            Message::StripScroll(screen, step) => self.scroll_strip(screen, step),
            Message::StripPress(target, point) => self.press_strip(target, point),
            Message::LayoutScroll(delta) => {
                let scroll = self
                    .layout_scroll
                    .saturating_add(delta)
                    .clamp(0, self.layout_max_scroll());
                if scroll != self.layout_scroll {
                    self.layout_scroll = scroll;
                    self.menu.cancel();
                }
            }
            Message::LayoutResized(size) => {
                self.list_drag_end();
                self.menu.cancel();
                self.layout_viewport = size;
                self.layout_scroll = 0;
                self.reveal_strip_items();
                return self.capture_previews();
            }
            Message::DisplayScale(scale) => {
                self.display_scale = scale;
                self.list_drag_end();
                if self.view.mode() == ViewMode::Layout
                    || self.thumb == super::ThumbnailMode::Compact
                {
                    self.menu.cancel();
                    return self.capture_previews();
                }
            }
            Message::Query(q) => {
                self.menu.cancel();
                self.template_menu.cancel();
                self.list_drag_end();
                self.query = q;
                self.on_query_changed();
                self.strip_offsets.clear();
                self.reveal_strip_items();
            }
            Message::Menu(generation, event) => return self.menu_event(generation, event),
            Message::Direction(dir) => {
                self.menu.cancel();
                self.direction = dir;
                self.reveal_strip_items();
                self.save_view_preferences();
                return self.capture_previews();
            }
            Message::Run(target, command) => return self.run_command(target, command),
            Message::TemplateMenu(generation, event) => {
                if generation != self.template_menu.generation
                    || !self.template_menu.state.is_open()
                    || self.composing
                    || self.blurred
                {
                    return Task::none();
                }
                let target = self.template_target();
                if target != self.template_menu.target {
                    self.template_menu.cancel();
                    self.status = self.tr("target_stale").into();
                    return Task::none();
                }
                let template = self.template_menu.on_event(event);
                if !self.template_menu.state.is_open() {
                    self.template_menu.cancel();
                }
                if let (Some(target), Some(template)) = (target, template) {
                    if template.is_arrangement() {
                        self.preview_arrange_current(template);
                        return Task::none();
                    }
                    return self.run_command(target, Command::Template(template));
                }
                return Task::none();
            }
            Message::TemplateMenuToggle => {
                self.menu.cancel();
                let Some(target) = self
                    .template_target()
                    .filter(|_| !self.template_menu.state.is_open())
                else {
                    self.template_menu.cancel();
                    return Task::none();
                };
                let entries = super::menu::TemplateMenu::entries(self);
                self.template_menu.open(target, entries);
                return Task::none();
            }
            Message::UndoMove => return self.undo_move(),
            Message::SaveLayoutPreview => self.save_layout_preview(),
            Message::RestoreLayoutPreview => self.preview_layout_restore(),
            Message::BatchMovePreview(screen) => self.preview_batch_move(screen),
            Message::BatchTemplatePreview(template) => self.preview_batch_template(template),
            Message::ArrangeCurrentPreview(template) => self.preview_arrange_current(template),
            Message::ArrangeSelectedPreview(template) => self.preview_arrange_selected(template),
            Message::ArrangeScreen(screen) => self.set_arrange_screen(screen),
            Message::ConfirmArrange => return self.confirm_arrange(),
            Message::CancelArrange => self.cancel_arrange(),
            Message::ResolveRestoreMatch(saved, candidate) => {
                self.resolve_restore_match(saved, candidate)
            }
            Message::ConfirmBatch => return self.confirm_batch(),
            Message::CancelBatch => self.cancel_batch(),
            Message::WindowId(id) => {
                self.manager_window_id = id;
                if let Some(id) = id {
                    let icon = iced::window::run(id, |window| {
                        use iced::window::raw_window_handle::RawWindowHandle;
                        if let Ok(RawWindowHandle::Win32(handle)) =
                            window.window_handle().map(|handle| handle.as_raw())
                        {
                            crate::win32::set_manager_icons(handle.hwnd.get() as usize);
                            crate::win32::a11y::attach(handle.hwnd.get() as usize);
                            return handle.hwnd.get() as usize;
                        }
                        0
                    });
                    let startup = Task::batch([
                        icon.map(Message::ManagerReady),
                        iced::window::scale_factor(id).map(Message::DisplayScale),
                    ]);
                    if self.manager_topmost {
                        return Task::batch([
                            startup,
                            iced::window::set_level(id, iced::window::Level::AlwaysOnTop),
                        ]);
                    }
                    return startup;
                }
                return self.manager_ready(0);
            }
            Message::DesktopScreensChanged(screens) => {
                if self.screens != screens {
                    self.list_drag_end();
                    self.menu.cancel();
                    self.offscreen_panel = false;
                    self.last_move = None;
                    self.arrange_preview = None;
                    self.cancel_batch();
                    self.refresh();
                    if self.status.is_empty() {
                        self.status = self.tr("screens_changed").into();
                    }
                    return self.capture_previews();
                }
            }
            Message::DesktopWindowListChanged => {
                self.refresh();
                return self.capture_previews();
            }
            Message::DesktopWindowPlacement(hwnd, placement) => {
                if !self
                    .drag
                    .as_ref()
                    .is_some_and(|drag| drag.hwnd == hwnd && !drag.minimized)
                {
                    // A queued observation can predate a synchronous drop or undo.
                    let current = crate::win32::window_placement(hwnd);
                    if current == placement {
                        return self.sync_window(hwnd, placement);
                    }
                }
            }
            Message::PreviewReady(hwnd, generation, preview) => {
                self.previews.accept(hwnd, generation, preview);
            }
            Message::ToggleManagerTopmost => {
                self.manager_topmost = !self.manager_topmost;
                if let Some(id) = self.manager_window_id {
                    let level = if self.manager_topmost {
                        iced::window::Level::AlwaysOnTop
                    } else {
                        iced::window::Level::Normal
                    };
                    return iced::window::set_level(id, level);
                }
            }
            Message::DragStart(hwnd, cx, cy, vw, vh) => {
                if self.menu.state.is_open() {
                    self.menu.cancel();
                }
                self.drag_start(hwnd, cx, cy, Size::new(vw, vh));
            }
            Message::DragMove(cx, cy, vw, vh) => {
                return self.drag_move_live(cx, cy, Size::new(vw, vh));
            }
            Message::DragEnd => return self.drag_end(),
            Message::CardReleased(position) => return self.card_released(position),
        }
        Task::none()
    }

    pub(super) fn apply_defaults(&mut self, defaults: &Settings) -> Task<Message> {
        self.hotkey_errors = Default::default();
        self.startup_mode = defaults.startup;
        self.close_action = defaults.close_action;
        self.hotkey_setting = defaults
            .toggle
            .map_or_else(|| "off".into(), |key| key.to_storage());
        self.foreground_hotkey_setting = defaults
            .move_foreground
            .map_or_else(|| "off".into(), |key| key.to_storage());
        self.hide_foreground_hotkey_setting = defaults
            .hide_foreground
            .map_or_else(|| "off".into(), |key| key.to_storage());
        self.apply_choices(defaults.language, defaults.theme);
        self.system_dark = crate::win32::system_uses_dark();
        self.thumb = super::ThumbnailMode::Large;
        self.direction = defaults.direction;
        self.privacy_mode = defaults.privacy_mode;
        let task = self.save_ignore_settings(defaults);
        if self.status.is_empty() {
            self.status = self.tr("reset_done").into();
        }
        task
    }

    pub(super) fn ignore_target(&mut self, target: WindowTarget, app_wide: bool) -> Task<Message> {
        self.menu.cancel();
        let Some(win) = self
            .windows
            .iter()
            .find(|win| win.target() == target)
            .cloned()
        else {
            self.status = self.tr("target_stale").into();
            return Task::none();
        };
        let rule = if app_wide {
            crate::ignore::rule_for_app(&win)
        } else {
            crate::ignore::rule_for_window(&win)
        };
        let canonical = rule.storage();
        let mut current = settings::load();
        if current.ignore_rules.iter().any(|item| item == &canonical) {
            self.status = self.tr("ignore_exists").into();
            return Task::none();
        }
        current.ignore_rules.push(canonical);
        current.privacy_mode = self.privacy_mode;
        if let Err(error) = settings::save(&current) {
            self.status = self.failure("save_failed", &error);
            return Task::none();
        }
        self.ignore_rules = crate::ignore::parse_rules(&current.ignore_rules.join(";"));
        self.ignore_input = current.ignore_rules.join(";");
        self.apply_ignore_filter();
        let previews = self.capture_previews();
        let name = if app_wide { win.program } else { win.title };
        self.status = self
            .tr(if app_wide {
                "ignore_app_done"
            } else {
                "ignore_window_done"
            })
            .replace("{name}", &name);
        previews
    }

    fn request_update_check(&mut self) -> Task<Message> {
        self.menu.cancel();
        if self.update_checking {
            return Task::none();
        }
        self.update_checking = true;
        self.status = self.tr("update_checking").into();
        crate::update_check::spawn_check();
        Task::none()
    }

    fn update_status_text(&self, outcome: &crate::update_check::UpdateOutcome) -> String {
        use crate::update_check::UpdateOutcome;
        match outcome {
            UpdateOutcome::Available { latest, current } => self
                .tr("update_available")
                .replace("{latest}", latest)
                .replace("{current}", current),
            UpdateOutcome::UpToDate { version } => {
                self.tr("update_uptodate").replace("{version}", version)
            }
            UpdateOutcome::NoRelease => self.tr("update_no_release").into(),
            UpdateOutcome::InvalidTag(tag) => {
                let reason = self.tr("invalid_tag").replace("{tag}", tag);
                self.tr("update_failed").replace("{error}", &reason)
            }
            UpdateOutcome::WindowsError(code) => {
                self.failure("update_failed", &std::io::Error::from_raw_os_error(*code))
            }
            UpdateOutcome::Failed(reason) => self.tr("update_failed").replace("{error}", reason),
        }
    }

    fn tray_event(&mut self, event: crate::win32::tray::TrayEvent) -> Task<Message> {
        use crate::win32::tray::TrayEvent;
        match event {
            TrayEvent::Show => self.show_manager(false),
            TrayEvent::CheckUpdate => self.request_update_check(),
            TrayEvent::AvailabilityChanged(available) => {
                self.tray_unavailable = !available;
                if self.hidden() && !available {
                    self.show_manager(false)
                } else {
                    Task::none()
                }
            }
            TrayEvent::ReconcileHidden => {
                self.reconcile_hidden();
                Task::none()
            }
            TrayEvent::RestoreHidden(ids, activate) => {
                self.restore_hidden_ids(&ids, None, activate)
            }
            TrayEvent::Exit => {
                self.menu.cancel();
                return self.request_exit();
            }
        }
    }

    fn list_press(&mut self, hwnd: usize) {
        let _ = self.select_with_modifiers(hwnd, self.shift_pressed, self.control_pressed);
    }

    fn save_view_preferences(&mut self) {
        let mut current = settings::load();
        current.thumb = match self.thumb {
            super::ThumbnailMode::Large => SavedThumbnailMode::Large,
            super::ThumbnailMode::Small => SavedThumbnailMode::Small,
            super::ThumbnailMode::Compact => SavedThumbnailMode::Compact,
        };
        current.direction = self.direction;
        if let Err(error) = settings::save(&current) {
            self.status = self.failure("save_failed", &error);
        } else if self.settings.is_some() {
            self.status = self.tr("preferences_saved").into();
        }
    }
}
