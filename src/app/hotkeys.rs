use super::{App, Message, UndoBatch};
use crate::global_hotkey::{HotKey, HotKeyEvent, MOVE_FOREGROUND_ID, TOGGLE_ID};
use crate::i18n::errors;
use crate::model::WindowTarget;
use crate::{settings, win32};
use iced::Task;

impl App {
    pub(super) fn register_hotkeys(&mut self, hwnd: usize) {
        self.hotkeys = win32::Bindings::new(hwnd);
        let toggle = HotKey::parse(&self.hotkey_setting);
        let foreground = HotKey::parse(&self.foreground_hotkey_setting);
        let hide = HotKey::parse(&self.hide_foreground_hotkey_setting);
        // One busy chord must not disable the other one.
        if let Err(error) = self.hotkeys.replace(toggle, None, None, || Ok(())) {
            self.hotkey_errors[0] = Some((self.hotkey_setting.clone(), error));
        }
        if let Err(error) = self
            .hotkeys
            .replace(self.hotkeys.toggle, foreground, None, || Ok(()))
        {
            self.hotkey_errors[1] = Some((self.foreground_hotkey_setting.clone(), error));
        }
        if let Err(error) = self.hotkeys.replace(
            self.hotkeys.toggle,
            self.hotkeys.move_foreground,
            hide,
            || Ok(()),
        ) {
            self.hotkey_errors[2] = Some((self.hide_foreground_hotkey_setting.clone(), error));
        }
    }

    pub(super) fn save_global_hotkey(&mut self, id: i32, raw: &str, name: &str) -> Task<Message> {
        let Some(hotkey) = settings::validate(&raw.to_ascii_lowercase(), id) else {
            self.status = format!("{name} · {}", self.tr("hotkey_invalid"));
            return Task::none();
        };
        let mut current = settings::load();
        let (toggle, foreground, hide, index) = if id == TOGGLE_ID {
            current.toggle = hotkey;
            (
                hotkey,
                self.hotkeys.move_foreground,
                self.hotkeys.hide_foreground,
                0,
            )
        } else if id == MOVE_FOREGROUND_ID {
            current.move_foreground = hotkey;
            (self.hotkeys.toggle, hotkey, self.hotkeys.hide_foreground, 1)
        } else {
            current.hide_foreground = hotkey;
            (self.hotkeys.toggle, self.hotkeys.move_foreground, hotkey, 2)
        };
        let chords = [
            current.toggle,
            current.move_foreground,
            current.hide_foreground,
        ];
        if chords
            .iter()
            .any(|key| key.is_some() && chords.iter().filter(|other| other == &key).count() > 1)
        {
            self.status = format!("{name} {raw} · {}", self.tr("hotkey_unavailable"));
            return Task::none();
        }
        if let Err(error) = self
            .hotkeys
            .replace(toggle, foreground, hide, || settings::save(&current))
        {
            let active = if id == TOGGLE_ID {
                self.hotkeys.toggle
            } else if id == MOVE_FOREGROUND_ID {
                self.hotkeys.move_foreground
            } else {
                self.hotkeys.hide_foreground
            };
            let active = active.map_or_else(|| "off".into(), HotKey::to_storage);
            self.status = self
                .tr("hotkey_save_failed")
                .replace("{name}", name)
                .replace("{key}", raw)
                .replace("{active}", &active)
                .replace("{error}", &errors::describe(self.language, &error));
            return Task::none();
        }
        self.hotkey_errors[index] = None;
        let value = hotkey.map_or_else(|| "off".into(), HotKey::to_storage);
        self.status = format!("{name} · {value}");
        if id == TOGGLE_ID {
            self.hotkey_setting = value;
        } else if id == MOVE_FOREGROUND_ID {
            self.foreground_hotkey_setting = value;
        } else {
            self.hide_foreground_hotkey_setting = value;
        }
        Task::none()
    }

    pub(super) fn global_hotkey(&mut self, event: HotKeyEvent) -> Task<Message> {
        match event {
            HotKeyEvent::Show => self.show_manager(false),
            HotKeyEvent::Pressed { id, .. }
                if Some(id) == self.hotkeys.toggle.map(HotKey::registration_id) =>
            {
                self.show_manager(true)
            }
            HotKeyEvent::Pressed {
                id,
                foreground,
                cursor,
            } if Some(id) == self.hotkeys.move_foreground.map(HotKey::registration_id) => {
                self.status = self
                    .move_foreground_global(foreground, cursor, win32::foreground_window_target)
                    .unwrap_or_else(|error| errors::describe(self.language, &error));
                Task::none()
            }
            HotKeyEvent::Pressed { id, foreground, .. }
                if Some(id) == self.hotkeys.hide_foreground.map(HotKey::registration_id) =>
            {
                self.status =
                    self.hide_foreground_global(foreground, win32::foreground_window_target);
                Task::none()
            }
            // Queued before a shortcut was disabled or reassigned.
            _ => Task::none(),
        }
    }

    pub(super) fn show_manager(&mut self, toggle: bool) -> Task<Message> {
        self.menu.cancel();
        self.template_menu.cancel();
        if self.manager_hwnd == 0 {
            return Task::none();
        }
        if !self.hidden() && win32::is_foreground(self.manager_hwnd) {
            self.reconcile_hidden();
            if toggle {
                if let Err(error) = win32::minimize_manager(self.manager_hwnd) {
                    self.status = errors::describe(self.language, &error);
                }
            }
            return Task::none();
        }
        if self.hidden() {
            // Restore visibility first. Windows may still deny foreground activation.
            if !win32::set_manager_visible(self.manager_hwnd, true) {
                return self.request_exit();
            }
            self.manager_state = super::lifecycle::ManagerState::Visible;
        }
        let recalled = win32::recall_with_window(self.manager_hwnd);
        let notice = self.take_restore_notice();
        self.refresh();
        self.reconcile_hidden();
        if let Err(error) = recalled {
            self.status = self.failure("recall_failed", &error);
        }
        if let Some(notice) = notice {
            if !self.status.is_empty() {
                self.status.push_str(" · ");
            }
            self.status.push_str(&notice);
        }
        self.capture_previews()
    }

    fn move_foreground_global(
        &mut self,
        target: Option<WindowTarget>,
        cursor: Option<(i32, i32)>,
        current: impl FnOnce() -> Option<WindowTarget>,
    ) -> std::io::Result<String> {
        use std::io::Error;
        let target = target.ok_or_else(|| Error::other(errors::FOREGROUND_GONE))?;
        if target.pid == std::process::id() {
            return Err(Error::other(errors::FOREGROUND_MANAGER));
        }
        let screens = win32::enumerate_screens()?;
        let (index, _) = cursor
            .and_then(|point| super::commands::screen_at_cursor(&screens, point))
            .ok_or_else(|| Error::other(errors::POINTER_UNKNOWN))?;
        let before = win32::capture_position(target, &screens)?;
        if current() != Some(target) {
            return Err(Error::other(errors::FOREGROUND_CHANGED));
        }
        win32::move_window_to_screen(target.hwnd, index, &screens)?;
        let after = win32::window_placement(target.hwnd)
            .filter(|place| win32::is_current(target) && place.monitor == screens[index].monitor)
            .ok_or_else(|| Error::other(errors::POINTER_MOVE_FAILED))?;
        if before.changed(after) {
            self.last_move = Some(UndoBatch::single(before));
        }
        Ok(self
            .tr("foreground_moved")
            .replace("{screen}", &(index + 1).to_string()))
    }

    pub(super) fn hide_foreground_global(
        &mut self,
        target: Option<WindowTarget>,
        current: impl FnOnce() -> Option<WindowTarget>,
    ) -> String {
        let Some(target) = target else {
            return self.tr("hide_foreground_gone").into();
        };
        if target.pid == std::process::id() {
            return self.tr("hide_foreground_manager").into();
        }
        if current() != Some(target) {
            return self.tr("hide_foreground_changed").into();
        }
        match self.hide_targets(&[target]) {
            Ok(()) => {
                if let Ok(screens) = win32::enumerate_screens() {
                    let screen = win32::cursor_position()
                        .ok()
                        .and_then(|point| super::commands::screen_at_cursor(&screens, point))
                        .and_then(|(index, _)| screens.get(index))
                        .or_else(|| screens.first());
                    if let Some(screen) = screen {
                        let _ = win32::activation_hint(screen, &self.status);
                    }
                }
                self.status.clone()
            }
            Err(error) => self.failure("hide_failed", &error),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::shortcuts::Shortcut;

    #[test]
    #[ignore = "requires a private Windows desktop"]
    fn shortcut_native_settings_report_conflict_and_reload_the_saved_keys() {
        if std::env::var_os("WM_HOTKEY_TEST_CHILD").is_some() {
            return isolated_settings_child();
        }
        let root = std::env::current_dir()
            .unwrap()
            .join("target")
            .join(format!("hotkey-test-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let result = std::process::Command::new(std::env::current_exe().unwrap())
            .env("LOCALAPPDATA", &root)
            .env("WM_HOTKEY_TEST_CHILD", "1")
            .arg("--ignored")
            .arg("--exact")
            .arg("app::hotkeys::tests::shortcut_native_settings_report_conflict_and_reload_the_saved_keys")
            .status()
            .unwrap();
        assert!(result.success());
        let saved = std::fs::read_to_string(root.join("Window Move/settings.txt")).unwrap();
        assert!(saved.contains("toggle=ctrl+alt+j\nmove_foreground=off"));
        std::fs::remove_dir_all(root).unwrap();
    }

    fn isolated_settings_child() {
        let root = std::env::current_dir().unwrap().join("target");
        assert!(settings::path().starts_with(root) && !settings::path().exists());
        let guard = win32::GlobalHotKey::new().unwrap();
        assert!(guard.is_primary());
        let mut rival = win32::Bindings::new(guard.hwnd());
        let space = HotKey::parse("ctrl+alt+space");
        let move_key = HotKey::parse("ctrl+alt+m");
        rival.replace(space, None, None, || Ok(())).unwrap();
        let mut app = App::new(&[]);
        app.register_hotkeys(guard.hwnd());
        assert_eq!(app.hotkeys.toggle, None);
        assert_eq!(app.hotkeys.move_foreground, move_key);
        assert!(app.hotkey_errors[0].as_ref().unwrap().0 == "ctrl+alt+space");
        assert!(!settings::path().exists());
        drop(rival);
        let _ = app.update(Message::SaveHotKey);
        assert_eq!(app.hotkeys.toggle, space);
        assert!(app.hotkey_errors[0].is_none());
        for invalid in ["invalid", "ctrl+alt+space", "ctrl+alt+m"] {
            let _ = app.update(Message::HotKeyInput(invalid.into()));
            let _ = app.update(Message::SaveHotKey);
            assert_eq!(settings::load().toggle, space);
            assert_eq!(app.hotkeys.toggle, space);
            assert!(!app.status.is_empty());
        }
        let _ = app.update(Message::HotKeyInput("Ctrl+Alt+J".into()));
        let _ = app.update(Message::SaveHotKey);
        assert_eq!(app.hotkeys.toggle, HotKey::parse("ctrl+alt+j"));
        assert_eq!(app.hotkeys.move_foreground, move_key);
        assert_eq!(app.hotkeys.hide_foreground, None);
        let _ = app.update(Message::HideForegroundHotKeyInput("ctrl+alt+h".into()));
        let _ = app.update(Message::SaveHideForegroundHotKey);
        let hide = HotKey::parse("ctrl+alt+h");
        assert_eq!(app.hotkeys.hide_foreground, hide);
        assert_eq!(settings::load().hide_foreground, hide);
        for invalid in ["invalid", "ctrl+alt+j", "ctrl+alt+m"] {
            let _ = app.update(Message::HideForegroundHotKeyInput(invalid.into()));
            let _ = app.update(Message::SaveHideForegroundHotKey);
            assert_eq!(settings::load().hide_foreground, hide);
            assert_eq!(app.hotkeys.hide_foreground, hide);
            assert_eq!(app.hotkeys.toggle, HotKey::parse("ctrl+alt+j"));
            assert_eq!(app.hotkeys.move_foreground, move_key);
        }
        let _ = app.update(Message::ForegroundHotKeyInput("off".into()));
        let _ = app.update(Message::SaveForegroundHotKey);
        assert!(app.hotkeys.move_foreground.is_none());
        drop(app);
        let mut reopened = App::new(&[]);
        reopened.register_hotkeys(guard.hwnd());
        assert_eq!(reopened.hotkeys.toggle, HotKey::parse("ctrl+alt+j"));
        assert_eq!(reopened.hotkeys.move_foreground, None);
        assert_eq!(reopened.hotkeys.hide_foreground, hide);
        let _ = reopened.update(Message::HideForegroundHotKeyInput("off".into()));
        let _ = reopened.update(Message::SaveHideForegroundHotKey);
        assert_eq!(reopened.hotkeys.hide_foreground, None);
        assert_eq!(settings::load().hide_foreground, None);
    }

    #[test]
    #[ignore = "requires a private Windows desktop with disposable fixtures"]
    fn desktop_foreground_move_rechecks_identity_then_undoes_only_that_target() {
        use std::process::{Child, Command};
        use std::time::{Duration, Instant};
        struct Fixture(Child);
        impl Drop for Fixture {
            fn drop(&mut self) {
                let _ = self.0.kill();
                let _ = self.0.wait();
            }
        }

        let mut app = App {
            screens: win32::enumerate_screens().unwrap(),
            ..App::default()
        };
        let fixture = |title: &str| {
            let child = Fixture(
                Command::new("pwsh")
                    .args([
                        "-NoProfile",
                        "-STA",
                        "-File",
                        "scripts/smoke-full.ps1",
                        "-FixtureTitle",
                        title,
                    ])
                    .spawn()
                    .unwrap(),
            );
            let start = Instant::now();
            loop {
                if let Some(win) = win32::enumerate_windows(0, &app.screens)
                    .into_iter()
                    .find(|win| win.pid == child.0.id() && win.title == title)
                {
                    return (child, win.target());
                }
                assert!(
                    start.elapsed() < Duration::from_secs(10),
                    "fixture did not appear"
                );
                std::thread::sleep(Duration::from_millis(40));
            }
        };
        let _settings = crate::app::menu_tests::IsolatedSettings::new();
        let (_first, target) = fixture("ForegroundFixture");
        let (_second, other) = fixture("FocusChangedFixture");
        let before = win32::window_placement(target.hwnd).unwrap();
        let untouched = win32::window_placement(other.hwnd).unwrap();
        let screen = app.screens[0].rect;
        let cursor = Some((screen.left + 1, screen.top + 1));
        // Non-input desktops have no system foreground. Supply only that
        // observation, and exercise native placement and undo on real windows.
        assert!(app
            .move_foreground_global(Some(target), cursor, || Some(other))
            .is_err());
        assert_eq!(win32::window_placement(target.hwnd), Some(before));
        assert!(app.last_move.is_none());
        app.move_foreground_global(Some(target), cursor, || Some(target))
            .unwrap();
        let after = win32::window_placement(target.hwnd).unwrap();
        assert_ne!(after.rect, before.rect);
        assert_eq!(after.monitor, app.screens[0].monitor);
        assert_eq!(after.topmost, before.topmost);
        assert_eq!(win32::window_placement(other.hwnd), Some(untouched));
        let _ = app.handle_shortcut(Shortcut::UndoMove, true);
        assert_eq!(win32::window_placement(target.hwnd), Some(before));
        assert_eq!(win32::window_placement(other.hwnd), Some(untouched));
        assert!(app.last_move.is_none());
        assert_eq!(
            app.hide_foreground_global(Some(target), || Some(other)),
            app.tr("hide_foreground_changed")
        );
        assert_eq!(win32::window_placement(target.hwnd), Some(before));
        assert_eq!(
            app.hide_foreground_global(Some(target), || Some(target)),
            app.tr("hidden_with_undo")
        );
        assert!(win32::window_placement(target.hwnd).is_none());
        assert_eq!(win32::window_placement(other.hwnd), Some(untouched));
        let _ = app.update(Message::UndoHidden);
        assert_eq!(win32::window_placement(target.hwnd), Some(before));
        assert!(app.hidden.is_empty());
        println!(
            "target={} other={} moved={:?} undo={:?}",
            target.hwnd, other.hwnd, after.rect, before.rect
        );
    }
}
