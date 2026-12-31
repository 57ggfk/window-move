use super::recorder::Action;
use super::{App, Message, UndoBatch};
use crate::global_hotkey::{HotKey, HotKeyEvent};
use crate::i18n::errors;
use crate::model::WindowTarget;
use crate::{settings, win32};
use iced::Task;

impl App {
    pub(super) fn register_hotkeys(&mut self, hwnd: usize) {
        self.hotkeys = win32::Bindings::new(hwnd);
        // One busy chord must not disable another action.
        for (index, key) in self.configured.iter().enumerate() {
            let mut keys = self.hotkeys.keys();
            keys[index] = self.hotkey_enabled(index).then_some(*key).flatten();
            self.hotkey_errors[index] = self
                .hotkeys
                .replace(keys[0], keys[1], keys[2], || Ok(()))
                .err();
        }
    }

    pub(super) fn hotkey_label(&self, key: Option<HotKey>) -> String {
        key.map_or_else(|| self.tr("hotkey_unset").to_owned(), |key| key.to_string())
    }

    pub(super) fn save_global_hotkey(
        &mut self,
        action: Action,
        candidate: Option<HotKey>,
        enabled: bool,
    ) -> bool {
        let raw = candidate.map_or_else(|| "off".into(), HotKey::to_storage);
        let Some(key) = settings::validate(&raw, action.id()) else {
            self.status = self.tr("hotkey_invalid").into();
            return false;
        };
        let value = self.hotkey_label(key);
        let name = self.tr(action.label());
        if let Some(owner) = Action::ALL.into_iter().find(|other| {
            *other != action && key.is_some() && self.configured[*other as usize] == key
        }) {
            self.status = self
                .tr("hotkey_duplicate")
                .replace("{key}", &value)
                .replace("{name}", self.tr(owner.label()));
            return false;
        }
        let index = action as usize;
        let mut current = settings::load();
        match action {
            Action::Toggle => current.toggle = key,
            Action::Move => current.move_foreground = key,
            Action::Hide => current.hide_foreground = key,
        }
        set_hotkey_enabled(&mut current, action, enabled);
        // Keep other unavailable settings on disk, but only stage the requested
        // change against registrations that actually succeeded.
        let mut next = self.hotkeys.keys();
        next[index] = enabled.then_some(key).flatten();
        if let Err(error) = self
            .hotkeys
            .replace(next[0], next[1], next[2], || settings::save(&current))
        {
            let active = if self.hotkey_disabled[index] {
                self.tr("hotkey_disabled").to_owned()
            } else {
                self.hotkey_label(self.hotkeys.keys()[index])
            };
            self.status = self
                .tr("hotkey_save_failed")
                .replace("{name}", name)
                .replace("{key}", &value)
                .replace("{active}", &active)
                .replace("{error}", &errors::describe(self.language, &error));
            return false;
        }
        self.hotkey_errors[index] = None;
        self.configured[index] = key;
        self.hotkey_disabled[index] = !enabled;
        self.status = if enabled {
            format!("{name} · {value}")
        } else {
            format!("{name} · {value} · {}", self.tr("hotkey_disabled"))
        };
        true
    }

    pub(super) fn toggle_global_hotkey(&mut self, action: Action, enabled: bool) -> bool {
        let key = self.configured[action as usize];
        if !self.save_global_hotkey(action, key, enabled) {
            return false;
        }
        let name = self.tr(action.label());
        let state = self.tr(if enabled {
            "hotkey_enabled"
        } else {
            "hotkey_disabled"
        });
        self.status = format!("{name} · {state}");
        true
    }

    pub(super) fn restore_global_hotkey(&mut self, action: Action) -> bool {
        if !self.save_global_hotkey(action, action.default_key(), true) {
            return false;
        }
        let name = self.tr(action.label());
        let value = self.hotkey_label(action.default_key());
        self.status = self
            .tr("hotkey_restored")
            .replace("{name}", name)
            .replace("{key}", &value);
        true
    }

    pub(super) fn hotkey_enabled(&self, index: usize) -> bool {
        !self.hotkey_disabled[index]
    }

    pub(super) fn hotkey_is_default(&self, action: Action) -> bool {
        let index = action as usize;
        !self.hotkey_disabled[index] && self.configured[index] == action.default_key()
    }

    fn active_action(&self, id: i32) -> Option<Action> {
        let keys = self.hotkeys.keys();
        Action::ALL.into_iter().find(|action| {
            let index = *action as usize;
            self.hotkey_enabled(index) && keys[index].map(HotKey::registration_id) == Some(id)
        })
    }

    pub(super) fn global_hotkey(&mut self, event: HotKeyEvent) -> Task<Message> {
        let HotKeyEvent::Pressed {
            id,
            generation,
            foreground,
            cursor,
        } = event
        else {
            return self.show_manager(false);
        };
        if generation != self.hotkeys.generation() {
            return Task::none();
        }
        let Some(action) = self.active_action(id) else {
            return Task::none();
        };
        let keys = self.hotkeys.keys();
        if self.recording.is_some() {
            // Legacy files can bind Shift+Tab. If Windows eats the keydown,
            // preserve the recorder's back-tab behavior on the native path.
            if keys[action as usize] == HotKey::parse("shift+tab") {
                self.cancel_recording();
                self.hotkey_focus = None;
                return iced::widget::operation::focus_previous();
            }
            return self.update_recorder(super::recorder::Event::Capture(keys[action as usize]));
        }
        match action {
            Action::Toggle => return self.show_manager(true),
            Action::Move => {
                self.status = self
                    .move_foreground_global(foreground, cursor, win32::foreground_window_target)
                    .unwrap_or_else(|error| errors::describe(self.language, &error));
            }
            Action::Hide => {
                self.status =
                    self.hide_foreground_global(foreground, win32::foreground_window_target);
            }
        }
        Task::none()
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

fn set_hotkey_enabled(settings: &mut settings::Settings, action: Action, enabled: bool) {
    match action {
        Action::Toggle => settings.toggle_enabled = enabled,
        Action::Move => settings.move_foreground_enabled = enabled,
        Action::Hide => settings.hide_foreground_enabled = enabled,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::shortcuts::Shortcut;

    #[test]
    fn default_hotkeys_and_disabled_dispatch_are_stable() {
        assert_eq!(
            Action::Toggle.default_key(),
            HotKey::parse("ctrl+alt+space")
        );
        assert_eq!(Action::Move.default_key(), HotKey::parse("ctrl+alt+m"));
        assert_eq!(Action::Hide.default_key(), None);

        let key = HotKey::parse("ctrl+alt+j").unwrap();
        let mut app = App::default();
        app.configured[Action::Move as usize] = Some(key);
        app.hotkeys.move_foreground = Some(key);
        assert_eq!(app.active_action(key.registration_id()), Some(Action::Move));
        app.hotkey_disabled[Action::Move as usize] = true;
        assert_eq!(app.active_action(key.registration_id()), None);
    }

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
            .env("APPDATA", &root)
            .env("WM_HOTKEY_TEST_CHILD", "1")
            .arg("--ignored")
            .arg("--exact")
            .arg("app::hotkeys::tests::shortcut_native_settings_report_conflict_and_reload_the_saved_keys")
            .status()
            .unwrap();
        assert!(result.success());
        let saved = std::fs::read_to_string(root.join("Window Move/settings.txt")).unwrap();
        assert!(saved.contains(
            "toggle=ctrl+alt+f10\ntoggle_enabled=true\n\
             move_foreground=off\nmove_foreground_enabled=true\n\
             hide_foreground=off\nhide_foreground_enabled=true\n"
        ));
        std::fs::remove_dir_all(root).unwrap();
    }

    fn isolated_settings_child() {
        let root = std::env::current_dir().unwrap().join("target");
        assert!(settings::path().starts_with(root) && !settings::path().exists());
        let initial_toggle = HotKey::parse("ctrl+shift+f9");
        let move_key = HotKey::parse("ctrl+alt+f9");
        let initial = settings::Settings {
            toggle: initial_toggle,
            move_foreground: move_key,
            hide_foreground: None,
            ..Default::default()
        };
        settings::save(&initial).unwrap();
        let guard = win32::GlobalHotKey::isolated().unwrap();
        let mut rival = win32::Bindings::new(guard.hwnd());
        rival
            .replace(initial_toggle, None, None, || Ok(()))
            .unwrap();
        let mut app = App::new(&[]);
        app.register_hotkeys(guard.hwnd());
        assert_eq!(app.hotkeys.toggle, None);
        assert_eq!(app.hotkeys.move_foreground, move_key);
        use crate::app::recorder::{Control, Event};
        app.settings = Some(crate::app::view::Section::ForegroundHotKey);
        assert!(app.hotkey_errors[0].is_some());
        assert_eq!(app.configured[0], initial_toggle);
        let record = |app: &mut App, action, key| {
            let _ = app.update(Message::Recorder(Event::Activate(Control::Record(action))));
            let _ = app.update(Message::Recorder(Event::Capture(key)));
        };
        record(&mut app, Action::Hide, initial_toggle);
        assert!(app.status.contains(app.tr("toggle_hotkey")));
        assert_eq!(settings::load(), initial);
        let _ = app.update(Message::Recorder(Event::Activate(Control::Retry(
            Action::Toggle,
        ))));
        assert_eq!(app.configured[0], initial_toggle);
        assert_eq!(app.hotkeys.toggle, None);
        assert!(app
            .status
            .contains(&initial_toggle.expect("initial toggle").to_string()));
        assert!(app.hotkey_errors[0].is_some());
        assert_eq!(settings::load(), initial);
        drop(rival);
        let _ = app.update(Message::Recorder(Event::Activate(Control::Retry(
            Action::Toggle,
        ))));
        assert_eq!(app.hotkeys.toggle, initial_toggle);
        assert!(app.hotkey_errors[0].is_none());
        let before_failure = settings::load();
        let replacement = HotKey::parse("ctrl+shift+f10");
        let temp = settings::path().with_extension("txt.tmp");
        std::fs::create_dir(&temp).unwrap();
        record(&mut app, Action::Toggle, replacement);
        assert_eq!(app.configured[0], initial_toggle);
        assert_eq!(app.hotkeys.toggle, initial_toggle);
        assert_eq!(settings::load(), before_failure);
        assert!(app
            .status
            .contains(&initial_toggle.expect("initial toggle").to_string()));
        std::fs::remove_dir(temp).unwrap();
        record(&mut app, Action::Toggle, replacement);
        assert_eq!(app.hotkeys.toggle, replacement);

        let _ = app.update(Message::Recorder(Event::Activate(Control::Enable(
            Action::Toggle,
        ))));
        assert_eq!(app.hotkeys.toggle, None);
        assert_eq!(app.configured[0], replacement);
        assert!(app.hotkey_disabled[0]);
        assert_eq!(
            app.active_action(replacement.expect("replacement").registration_id()),
            None
        );
        let saved = settings::load();
        assert_eq!(saved.toggle, replacement);
        assert!(!saved.toggle_enabled);

        let replacement_two = HotKey::parse("ctrl+alt+f10");
        record(&mut app, Action::Toggle, replacement_two);
        assert_eq!(app.hotkeys.toggle, None);
        assert_eq!(app.configured[0], replacement_two);
        let saved = settings::load();
        assert_eq!(saved.toggle, replacement_two);
        assert!(!saved.toggle_enabled);

        let mut rival = win32::Bindings::new(guard.hwnd());
        rival
            .replace(replacement_two, None, None, || Ok(()))
            .unwrap();
        let _ = app.update(Message::Recorder(Event::Activate(Control::Enable(
            Action::Toggle,
        ))));
        assert_eq!(app.hotkeys.toggle, None);
        assert_eq!(app.configured[0], replacement_two);
        assert!(app.hotkey_disabled[0]);
        assert_eq!(settings::load().toggle, replacement_two);
        assert!(!settings::load().toggle_enabled);
        assert!(app
            .status
            .contains(&replacement_two.expect("replacement").to_string()));
        drop(rival);
        let _ = app.update(Message::Recorder(Event::Activate(Control::Enable(
            Action::Toggle,
        ))));
        assert_eq!(app.hotkeys.toggle, replacement_two);
        assert!(!app.hotkey_disabled[0]);
        assert_eq!(settings::load().toggle, replacement_two);
        assert!(settings::load().toggle_enabled);

        let hide = HotKey::parse("ctrl+shift+f11");
        record(&mut app, Action::Hide, hide);
        assert_eq!(app.hotkeys.hide_foreground, hide);
        assert_eq!(settings::load().hide_foreground, hide);
        for duplicate in [replacement_two, move_key] {
            record(&mut app, Action::Hide, duplicate);
            assert_eq!(settings::load().hide_foreground, hide);
            assert_eq!(app.hotkeys.keys(), [replacement_two, move_key, hide]);
        }
        let _ = app.update(Message::Recorder(Event::Activate(Control::Enable(
            Action::Hide,
        ))));
        assert_eq!(app.hotkeys.hide_foreground, None);
        assert_eq!(app.configured[2], hide);
        assert!(app.hotkey_disabled[2]);
        let saved = settings::load();
        assert_eq!(saved.hide_foreground, hide);
        assert!(!saved.hide_foreground_enabled);

        let _ = app.update(Message::Recorder(Event::Activate(Control::Clear(
            Action::Move,
        ))));
        assert!(app.hotkeys.move_foreground.is_none());
        drop(app);
        let mut reopened = App::new(&[]);
        reopened.register_hotkeys(guard.hwnd());
        assert_eq!(reopened.hotkeys.toggle, replacement_two);
        assert_eq!(reopened.hotkeys.move_foreground, None);
        assert_eq!(reopened.hotkeys.hide_foreground, None);
        assert_eq!(reopened.configured[2], hide);
        assert!(reopened.hotkey_disabled[2]);
        reopened.settings = Some(crate::app::view::Section::ForegroundHotKey);

        record(&mut reopened, Action::Hide, None);
        assert_eq!(reopened.hotkeys.hide_foreground, None);
        assert_eq!(settings::load().hide_foreground, None);
        assert!(!settings::load().hide_foreground_enabled);
        let temp = settings::path().with_extension("txt.tmp");
        std::fs::create_dir(&temp).unwrap();
        let _ = reopened.update(Message::Recorder(Event::Activate(Control::Reset(
            Action::Hide,
        ))));
        assert!(reopened.hotkey_disabled[2]);
        assert!(!settings::load().hide_foreground_enabled);
        std::fs::remove_dir(temp).unwrap();
        let _ = reopened.update(Message::Recorder(Event::Activate(Control::Reset(
            Action::Hide,
        ))));
        assert!(reopened.hotkey_is_default(Action::Hide));
        assert!(settings::load().hide_foreground_enabled);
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
