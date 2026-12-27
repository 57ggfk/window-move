use super::{global_toggle::ToggleMessage, App, Message, ViewMode};
use crate::global_hotkey::GlobalHotKeyConfig;
use iced::{Size, Task};

impl App {
    pub(super) fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Shortcut(key) => {
                return self.handle_shortcut(key, crate::win32::manager_focused())
            }
            Message::Composing(active) => {
                if active && !self.composing && self.menu.state.is_open() {
                    // Keep the panel visible, but retire pre-composition commands.
                    self.menu.generation += 1;
                }
                self.composing = active;
            }
            Message::Blur => {
                self.composing = false;
                self.menu.cancel();
                return self.drag_end();
            }
            Message::SearchSubmitted => {}
            Message::Refresh => {
                self.refresh();
                self.previews.clear();
                return self.capture_previews();
            }
            Message::GlobalHotKey(ToggleMessage::Pressed) => return self.toggle_global(),
            Message::HotKeyInput(value) => {
                self.menu.cancel();
                self.hotkey_setting = value;
            }
            Message::SaveHotKey => {
                self.menu.cancel();
                let raw = self.hotkey_setting.trim();
                if !GlobalHotKeyConfig::is_valid(raw) {
                    self.status = "快捷键格式无效，示例 ctrl+alt+space 或 off".into();
                    return Task::none();
                }
                let config = GlobalHotKeyConfig::parse(raw);
                let raw_config = GlobalHotKeyConfig::parse(raw);
                if raw != raw_config.to_storage() && raw_config.toggle.is_some() {
                    self.status = "快捷键格式无效，示例 ctrl+alt+space 或 off".into();
                    return Task::none();
                }
                let hotkey = config.toggle;
                if let Err(error) = crate::win32::register_global_hotkey(hotkey) {
                    self.status = format!("快捷键 {} 被占用或不可用: {error}", config.to_storage());
                    return Task::none();
                }
                if let Err(error) = crate::global_hotkey_config::save(hotkey) {
                    self.status = format!("快捷键设置保存失败: {error}");
                    return Task::none();
                }
                self.hotkey_setting = config.to_storage();
                self.status = match config.toggle {
                    Some(key) => format!("全局快捷键已设为 {key}"),
                    None => "全局快捷键已停用".into(),
                };
            }
            Message::SettingsSection(section) => {
                self.menu.cancel();
                self.settings = section;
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
            Message::Direction(dir) => {
                self.menu.cancel();
                self.direction = dir;
                return self.capture_previews();
            }
            Message::ThumbnailMode(mode) => {
                self.menu.cancel();
                self.thumb = mode;
            }
            Message::ListScrolled(y) => {
                // iced also reports the initial viewport and changes in its size.
                if self.list_scroll_y != y {
                    self.list_scroll_y = y;
                    self.menu.cancel();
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
                self.query = q;
            }
            Message::Select(hwnd) => {
                self.menu.cancel();
                self.status.clear();
                self.selected = Some(hwnd);
            }
            Message::Menu(generation, event) => return self.menu_event(generation, event),
            Message::Run(target, command) => return self.run_command(target, command),
            Message::UndoMove => return self.undo_move(),
            Message::WindowId(id) => {
                self.manager_window_id = id;
                if let Some(id) = id {
                    let icon = iced::window::run(id, |window| {
                        use iced::window::raw_window_handle::RawWindowHandle;
                        if let Ok(RawWindowHandle::Win32(handle)) =
                            window.window_handle().map(|handle| handle.as_raw())
                        {
                            crate::win32::set_manager_icons(handle.hwnd.get() as usize);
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
            Message::WindowSettled(hwnd, placement) => {
                if !self.drag.as_ref().is_some_and(|drag| drag.hwnd == hwnd)
                    && crate::win32::window_placement(hwnd) == placement
                {
                    return self.sync_window(hwnd, placement);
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
        }
        Task::none()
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
}
