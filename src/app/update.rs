use super::commands::Command;
use super::{
    foreground_move::ForegroundMoveMessage, global_toggle::ToggleMessage,
    system_theme::SystemThemeMessage, App, Message, ViewMode,
};
use crate::global_hotkey::{MOVE_FOREGROUND_ID, TOGGLE_ID};
use crate::settings::{self, Settings, ThumbnailMode as SavedThumbnailMode};
use iced::{Size, Task};

impl App {
    pub(super) fn update(&mut self, message: Message) -> Task<Message> {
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
                | Message::ListDropTarget(_)
                | Message::LayoutScroll(_)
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
            Message::Blur => {
                self.composing = false;
                self.control_pressed = false;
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
            Message::ListDragStart(hwnd, x, y) => self.list_drag_start(hwnd, x, y),
            Message::ListDragMove(x, y) => self.list_drag_move(x, y),
            Message::ListDragEnd => self.list_drag_end(),
            Message::ListDropTarget(screen) => return self.list_drop_target(screen),
            Message::GlobalHotKey(ToggleMessage::Pressed) => return self.toggle_global(),
            Message::GlobalForegroundMove(ForegroundMoveMessage::Pressed) => {
                return self.move_foreground_global()
            }
            Message::SystemThemeChanged(SystemThemeMessage::Changed) => {
                if self.theme_mode == crate::settings::ThemeMode::System {
                    self.system_dark = crate::win32::system_uses_dark();
                }
            }
            Message::ThemeModeSelected(mode) => {
                self.menu.cancel();
                self.theme_mode = mode;
                let mut current = settings::load();
                current.theme = mode;
                if let Err(error) = settings::save(&current) {
                    self.status = format!("主题设置保存失败: {error}");
                } else {
                    self.status = "主题设置已保存".into();
                }
            }
            Message::HotKeyInput(value) => {
                self.menu.cancel();
                self.hotkey_setting = value;
            }
            Message::ForegroundHotKeyInput(value) => {
                self.menu.cancel();
                self.foreground_hotkey_setting = value;
            }
            Message::ExclusionInput(value) => {
                self.menu.cancel();
                self.exclusion_input = value;
            }
            Message::SaveExclusionRules => {
                self.menu.cancel();
                let mut current = settings::load();
                let rules = crate::exclusion::parse_rules(&self.exclusion_input);
                current.exclude_rules = rules
                    .iter()
                    .map(|rule| match rule {
                        crate::exclusion::ExclusionRule::Program(value) => {
                            format!("program:{value}")
                        }
                        crate::exclusion::ExclusionRule::Title(value) => format!("title:{value}"),
                    })
                    .collect();
                if let Err(error) = settings::save(&current) {
                    self.status = format!("排除规则保存失败: {error}");
                } else {
                    let task = self.save_privacy_settings(&current);
                    self.status = format!("已保存 {} 条排除规则", self.exclude_rules.len());
                    return task;
                }
            }
            Message::ClearExclusionRules => {
                self.menu.cancel();
                let mut current = settings::load();
                current.exclude_rules.clear();
                if let Err(error) = settings::save(&current) {
                    self.status = format!("清空排除规则失败: {error}");
                } else {
                    let task = self.save_privacy_settings(&current);
                    self.status = "已清空排除规则".into();
                    return task;
                }
            }
            Message::TogglePrivacyMode => {
                self.menu.cancel();
                let mut current = settings::load();
                current.privacy_mode = !current.privacy_mode;
                if let Err(error) = settings::save(&current) {
                    self.status = format!("隐私模式保存失败: {error}");
                } else {
                    let task = self.save_privacy_settings(&current);
                    self.status = if self.privacy_mode {
                        "隐私模式已开启，已清理预览缓存".into()
                    } else {
                        "隐私模式已关闭，恢复缩略图抓取".into()
                    };
                    return task;
                }
            }
            Message::SaveHotKey => {
                self.menu.cancel();
                return self.save_global_hotkey(
                    TOGGLE_ID,
                    &self.hotkey_setting.clone(),
                    "唤出/隐藏",
                );
            }
            Message::SaveForegroundHotKey => {
                self.menu.cancel();
                return self.save_global_hotkey(
                    MOVE_FOREGROUND_ID,
                    &self.foreground_hotkey_setting.clone(),
                    "前台窗口移屏",
                );
            }
            Message::SettingsSection(section) => {
                self.menu.cancel();
                self.offscreen_panel = false;
                self.settings = section;
            }
            Message::ShowOffscreenPanel(open) => {
                self.menu.cancel();
                self.settings = None;
                self.offscreen_panel = open;
            }
            Message::ViewChanged(event) => {
                drop(self.drag_end());
                self.menu.cancel();
                if self.view.group.update(event).is_some() && self.view.mode() == ViewMode::Layout {
                    // Switching away drops the list's scrollable widget state.
                    self.list_scroll_y = 0.0;
                    return self.capture_previews();
                }
            }
            Message::ThumbnailMode(mode) => {
                self.menu.cancel();
                self.thumb = mode;
                self.save_view_preferences();
            }
            Message::ThumbnailModeSelected(mode) => {
                self.menu.cancel();
                self.thumb = mode;
                self.save_view_preferences();
                self.status = "视图偏好已保存".into();
            }
            Message::LanguageSelected(mode) => {
                self.menu.cancel();
                self.language_mode = mode;
                self.language =
                    crate::i18n::Language::resolve(mode, crate::win32::user_default_ui_language());
                self.view.tools = super::view::tools(self.language);
                crate::win32::set_tray_language(self.language);
                let mut current = settings::load();
                current.language = mode;
                if let Err(error) = settings::save(&current) {
                    self.status = format!("语言设置保存失败: {error}");
                } else {
                    self.status = "语言设置已保存".into();
                }
            }
            Message::ToggleStartup => {
                self.menu.cancel();
                let enabled = self.startup_mode == crate::settings::StartupMode::Manual;
                if let Err(error) = crate::win32::set_autostart_enabled(enabled) {
                    self.status = self
                        .tr("autostart_failed")
                        .replace("{error}", &error.to_string());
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
                    self.status = self
                        .tr("autostart_save_failed")
                        .replace("{error}", &error.to_string());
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
                let defaults = Settings::default();
                if let Err(error) = crate::win32::set_autostart_enabled(false) {
                    self.status = self
                        .tr("autostart_failed")
                        .replace("{error}", &error.to_string());
                    return Task::none();
                }
                self.startup_mode = defaults.startup;
                let _ = crate::win32::register_global_hotkey(TOGGLE_ID, defaults.toggle);
                let _ = crate::win32::register_global_hotkey(
                    MOVE_FOREGROUND_ID,
                    defaults.move_foreground,
                );
                if let Err(error) = settings::save(&defaults) {
                    self.status = format!("恢复默认失败: {error}");
                    return Task::none();
                }
                self.hotkey_setting = defaults
                    .toggle
                    .map_or_else(|| "off".into(), |key| key.to_storage());
                self.foreground_hotkey_setting = defaults
                    .move_foreground
                    .map_or_else(|| "off".into(), |key| key.to_storage());
                self.theme_mode = defaults.theme;
                self.system_dark = crate::win32::system_uses_dark();
                let task = self.save_privacy_settings(&defaults);
                self.thumb = super::ThumbnailMode::Large;
                self.direction = defaults.direction;
                self.status = "已恢复默认设置".into();
                return task;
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
                self.menu.cancel();
                self.layout_viewport = size;
                self.layout_scroll = 0;
                return self.capture_previews();
            }
            Message::DisplayScale(scale) => {
                self.display_scale = scale;
                if self.view.mode() == ViewMode::Layout {
                    self.menu.cancel();
                    return self.capture_previews();
                }
            }
            Message::Query(q) => {
                self.menu.cancel();
                self.template_menu.cancel();
                self.list_drag_end();
                self.query = q;
            }
            Message::Menu(generation, event) => return self.menu_event(generation, event),
            Message::Direction(dir) => {
                self.menu.cancel();
                self.direction = dir;
                self.save_view_preferences();
                return self.capture_previews();
            }
            Message::Run(target, command) => return self.run_command(target, command),
            Message::TemplateMenu(generation, event) => {
                if generation != self.template_menu.generation
                    || !self.template_menu.state.is_open()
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
                        }
                    });
                    let startup = Task::batch([
                        icon.discard(),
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
            }
            Message::DesktopScreensChanged(screens) => {
                if self.screens != screens {
                    self.menu.cancel();
                    self.offscreen_panel = false;
                    self.last_move = None;
                    self.cancel_batch();
                    self.status = "屏幕配置已变化，已刷新".into();
                    self.refresh();
                    return self.capture_previews();
                }
            }
            Message::DesktopWindowListChanged => {
                self.refresh();
                return self.capture_previews();
            }
            Message::DesktopWindowPlacement(hwnd, placement) => {
                if !self.drag.as_ref().is_some_and(|drag| drag.hwnd == hwnd)
                    && crate::win32::window_placement(hwnd) == placement
                {
                    let task = self.sync_window(hwnd, placement);
                    return iced::Task::batch([task, self.request_previews(Some(hwnd))]);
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
            UpdateOutcome::Failed(reason) => self.tr("update_failed").replace("{error}", reason),
        }
    }

    fn tray_event(&mut self, event: crate::win32::tray::TrayEvent) -> Task<Message> {
        use crate::win32::tray::TrayEvent;
        match event {
            TrayEvent::Show => {
                self.menu.cancel();
                let Some(_id) = self.manager_window_id else {
                    return Task::none();
                };
                let hwnd = unsafe { crate::win32::manager_hwnd() };
                if hwnd == 0 || crate::win32::is_foreground(hwnd) {
                    return Task::none();
                }
                if let Err(error) = crate::win32::recall_with_window(hwnd) {
                    self.status = format!("唤出失败: {error}");
                    return Task::none();
                }
                self.refresh();
                self.capture_previews()
            }
            TrayEvent::CheckUpdate => self.request_update_check(),
            TrayEvent::Exit => {
                self.menu.cancel();
                match self.manager_window_id {
                    Some(id) => iced::window::close(id),
                    None => Task::none(),
                }
            }
        }
    }

    fn list_press(&mut self, hwnd: usize) {
        self.menu.cancel();
        let extended = self.control_pressed;
        self.select_window(hwnd, extended);
    }

    fn toggle_global(&mut self) -> Task<Message> {
        self.menu.cancel();
        let manager = match self.manager_window_id {
            Some(id) => id,
            None => return Task::none(),
        };
        match super::global_toggle::toggle() {
            Ok(true) => return iced::window::minimize(manager, true),
            Ok(false) => {}
            Err(error) => {
                self.status = format!("唤出失败: {error}");
                return Task::none();
            }
        }
        self.refresh();
        self.capture_previews()
    }

    fn save_global_hotkey(&mut self, id: i32, raw: &str, name: &str) -> Task<Message> {
        let Some(hotkey) = settings::validate(raw, id) else {
            self.status = format!("{name}快捷键格式无效，示例 ctrl+alt+m 或 off");
            return Task::none();
        };
        if let Err(error) = crate::win32::register_global_hotkey(id, hotkey) {
            self.status = format!("{name}快捷键被占用或不可用: {error}");
            return Task::none();
        }
        let mut current = settings::load();
        let (toggle, move_foreground) = if id == TOGGLE_ID {
            (hotkey, current.move_foreground)
        } else {
            (current.toggle, hotkey)
        };
        current.toggle = toggle;
        current.move_foreground = move_foreground;
        if let Err(error) = settings::save(&current) {
            self.status = format!("{name}快捷键设置保存失败: {error}");
            return Task::none();
        }
        if id == TOGGLE_ID {
            self.hotkey_setting = hotkey.map_or_else(|| "off".into(), |key| key.to_storage());
        } else {
            self.foreground_hotkey_setting =
                hotkey.map_or_else(|| "off".into(), |key| key.to_storage());
        }
        self.status = match hotkey {
            Some(key) => format!("{name}全局快捷键已设为 {key}"),
            None => format!("{name}全局快捷键已停用"),
        };
        Task::none()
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
            self.status = format!("视图偏好保存失败: {error}");
        }
    }

    fn move_foreground_global(&mut self) -> Task<Message> {
        self.menu.cancel();
        let hwnd = crate::win32::foreground_window();
        if !crate::win32::is_valid_window(hwnd) {
            self.status = "前台窗口已失效，未移动".into();
            return Task::none();
        }
        if crate::win32::is_manager_window(hwnd) {
            self.status = "前台是管理器窗口，未移动".into();
            return Task::none();
        }
        let screens = match crate::win32::enumerate_screens() {
            Ok(screens) => screens,
            Err(error) => {
                self.status = format!("读取屏幕失败: {error}");
                return Task::none();
            }
        };
        let cursor = match crate::win32::cursor_position() {
            Ok(cursor) => cursor,
            Err(error) => {
                self.status = format!("读取鼠标位置失败: {error}");
                return Task::none();
            }
        };
        let Some((index, _)) = super::commands::screen_at_cursor(&screens, cursor) else {
            self.status = "鼠标不在任何屏幕上，未移动".into();
            return Task::none();
        };
        let target = match crate::win32::foreground_window_target() {
            Some(target) => target,
            None => {
                self.status = "无法识别前台窗口，未移动".into();
                return Task::none();
            }
        };
        let before = match crate::win32::capture_position(target, &screens) {
            Ok(before) => before,
            Err(error) => {
                self.status = format!("前台窗口不可移动: {error}");
                return Task::none();
            }
        };
        if let Err(error) = crate::win32::move_window_to_screen(hwnd, index, &screens) {
            self.status = format!("前台窗口移屏失败: {error}");
            return Task::none();
        }
        let after =
            crate::win32::window_placement(hwnd).filter(|_| crate::win32::is_current(target));
        if after.map(|placement| placement.monitor) != Some(screens[index].monitor) {
            self.status = "窗口没有移到鼠标所在屏幕".into();
            return Task::none();
        }
        if before.changed(after.unwrap()) {
            self.last_move = Some(super::UndoBatch::single(before));
        }
        crate::win32::set_foreground(hwnd);
        self.status = format!("已将前台窗口移到屏幕 {}", index + 1);
        Task::none()
    }
}
