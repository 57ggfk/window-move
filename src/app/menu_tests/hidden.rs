use super::{desktop_list, IsolatedSettings};
use crate::app::{tracking::WatchDesktop, App, Message};
use crate::hidden::{HiddenStore, RestoreFailure};
use crate::win32;
use crate::win32::tray::{self, TrayEvent};

#[link(name = "user32")]
extern "system" {
    fn GetActiveWindow() -> usize;
    fn GetFocus() -> usize;
    fn GetForegroundWindow() -> usize;
    fn SetActiveWindow(hwnd: usize) -> usize;
    fn SetFocus(hwnd: usize) -> usize;
    fn DestroyWindow(hwnd: usize) -> i32;
    fn IsWindow(hwnd: usize) -> i32;
    fn IsWindowVisible(hwnd: usize) -> i32;
    fn ShowWindow(hwnd: usize, command: i32) -> i32;
    fn SetWindowPos(
        hwnd: usize,
        after: usize,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        flags: u32,
    ) -> i32;
    fn SetWindowTextW(hwnd: usize, title: *const u16) -> i32;
}

struct OwnedWindow(usize);

impl Drop for OwnedWindow {
    fn drop(&mut self) {
        if unsafe { IsWindow(self.0) } != 0 {
            let _ = unsafe { DestroyWindow(self.0) };
        }
    }
}

fn visible(hwnd: usize) -> bool {
    (unsafe { IsWindowVisible(hwnd) }) != 0
}

fn alive(hwnd: usize) -> bool {
    (unsafe { IsWindow(hwnd) }) != 0
}

fn target(app: &crate::app::App, hwnd: usize) -> crate::model::WindowTarget {
    app.windows
        .iter()
        .find(|window| window.hwnd == hwnd)
        .map(crate::model::WindowInfo::target)
        .unwrap_or_else(|| win32::hidden::read_identity(hwnd).unwrap().target)
}

#[test]
#[ignore = "requires a private Windows desktop with disposable fixtures"]
fn desktop_hidden_keyboard_restores_only_checked_rows_then_tray_restores_the_rest() {
    use iced::keyboard::key::Named;
    let _profile = IsolatedSettings::new();
    let (mut app, handles) = desktop_list::<4>();
    let _windows = handles.map(OwnedWindow);
    let targets = handles.map(|hwnd| target(&app, hwnd));
    app.hide_targets(&targets).unwrap();
    let _ = app.update(Message::ShowHiddenPanel(true));
    let mut sorted = handles;
    sorted.sort_unstable();
    let mut cache = iced_runtime::user_interface::Cache::default();
    for key in [
        Named::Tab,
        Named::Space,
        Named::End,
        Named::Space,
        Named::Tab,
        Named::Enter,
    ] {
        let event = super::batch::press(
            iced::keyboard::Key::Named(key),
            iced::keyboard::Modifiers::empty(),
            None,
        );
        super::rendering::interaction::send(&mut app, &mut cache, iced::Point::ORIGIN, &[event]);
    }
    assert!(visible(sorted[0]) && visible(sorted[3]));
    assert!(app.hidden_selected.is_empty());
    assert_hidden(&app, &sorted[1..3]);
    let (ids, _) = tray::test_hidden_menu();
    assert_eq!(tray::test_next_event(), Some(TrayEvent::ReconcileHidden));
    app.suspend_manager();
    let _ = app.update(Message::Tray(TrayEvent::RestoreHidden(ids, false)));
    assert!(handles.into_iter().all(visible));
    assert_hidden(&app, &[]);
    assert!(!app.hidden_has_undo());
}

#[test]
#[ignore = "requires a private Windows desktop with disposable fixtures"]
fn desktop_hidden_show_preserves_system_state_focus_and_live_placement() {
    use crate::model::WindowState;
    let _profile = IsolatedSettings::new();
    let (mut app, [hwnd, sentinel]) = desktop_list();
    let _window = OwnedWindow(hwnd);
    let _sentinel = OwnedWindow(sentinel);
    let _ = app.update(Message::ShowHiddenPanel(true));
    for (command, expected) in [
        (9, WindowState::Normal),
        (6, WindowState::Minimized),
        (3, WindowState::Maximized),
    ] {
        unsafe { ShowWindow(hwnd, command) };
        let original = win32::window_placement(hwnd).unwrap();
        assert_eq!(original.state, expected);
        app.hide_targets(&[target(&app, hwnd)]).unwrap();
        assert!(!visible(hwnd));
        let mut saved = app.hidden.remove(hwnd).unwrap();
        assert_eq!(saved.state, expected);
        // The captured monitor no longer exists. Windows or the owner can
        // change placement and topmost while the window is still hidden.
        saved.monitor = usize::MAX;
        saved.screen_index = usize::MAX - 1;
        app.hidden.insert(saved).unwrap();
        let mut expected_rect = original.rect;
        if expected == WindowState::Normal {
            assert_ne!(
                unsafe { SetWindowPos(hwnd, usize::MAX, 154, 125, 380, 250, 0x10) },
                0
            );
            expected_rect = crate::model::Rect {
                left: 154,
                top: 125,
                right: 534,
                bottom: 375,
            };
        }
        unsafe {
            SetActiveWindow(sentinel);
            SetFocus(sentinel);
        }
        assert_eq!(unsafe { GetActiveWindow() }, sentinel);
        assert_eq!(unsafe { GetFocus() }, sentinel);
        let foreground = unsafe { GetForegroundWindow() };
        let _ = app.update(Message::HiddenRestoreAll);
        assert!(visible(hwnd), "{expected:?}: {}", app.status);
        assert_eq!(unsafe { GetActiveWindow() }, sentinel);
        assert_eq!(unsafe { GetFocus() }, sentinel);
        assert_eq!(unsafe { GetForegroundWindow() }, foreground);
        let after = win32::window_placement(hwnd).unwrap();
        assert_eq!(after.state, expected);
        assert!(after.topmost);
        assert_eq!(after.rect, expected_rect);
        assert_hidden(&app, &[]);
    }
}

#[test]
#[ignore = "requires a private Windows desktop with disposable fixtures"]
fn desktop_hidden_windows_survive_identity_checks_exit_and_partial_failure() {
    let _profile = IsolatedSettings::new();
    let (mut app, [first, second]) = desktop_list::<2>();
    let _first = OwnedWindow(first);
    let _second = OwnedWindow(second);
    let before_first = win32::window_placement(first).unwrap();

    let first_target = target(&app, first);
    app.hide_targets(&[first_target]).unwrap();
    assert!(!visible(first));
    assert_eq!(app.hidden.active_count(), 1);
    assert!(crate::hidden::path().exists());

    let stored = app.hidden.get(first).cloned().unwrap();
    let live = win32::hidden::read_identity(first).unwrap();
    assert_eq!(stored.verify_identity(&live), Ok(()));
    let mut tampered = stored.clone();
    tampered.title.push_str("-changed");
    assert!(matches!(
        win32::restore_hidden(&tampered),
        Err(RestoreFailure::Identity(_))
    ));
    assert!(!visible(first));
    app.ignore_rules =
        crate::ignore::parse_rules(&format!("window:{}|{}", stored.program, stored.title));

    let _ = app.update(Message::ShowHiddenPanel(true));
    let _ = app.update(Message::HiddenPress(stored.id()));
    let _ = app.update(Message::HiddenRestoreSelected);
    assert!(visible(first));
    assert_eq!(win32::window_placement(first).unwrap(), before_first);
    assert!(app.hidden.is_empty());

    let first_target = target(&app, first);
    app.hide_targets(&[first_target]).unwrap();
    assert!(!visible(first));
    let _ = app.update(crate::app::Message::UndoHidden);
    assert!(visible(first));
    assert!(app.hidden.is_empty());

    let second_target = target(&app, second);
    app.hide_targets(&[second_target]).unwrap();
    let _ = app.update(Message::HiddenRestoreAll);
    assert!(visible(second));
    assert_hidden(&app, &[]);

    let first_target = target(&app, first);
    let second_target = target(&app, second);
    app.hide_targets(&[first_target, second_target]).unwrap();
    assert!(!visible(first) && !visible(second));
    app.restore_hidden_on_exit();
    assert!(visible(first) && visible(second));
    assert!(app.hidden.is_empty());
    assert!(std::fs::read_to_string(crate::hidden::path())
        .unwrap()
        .contains("session=clean"));

    let first_target = target(&app, first);
    app.hide_targets(&[first_target]).unwrap();
    let loaded = HiddenStore::load().unwrap();
    assert!(loaded.crashed_with_hidden_windows());
    app = crate::app::App::startup(&[]);
    assert!(app.hidden_panel);
    assert_eq!(
        app.status,
        app.tr("hidden_crash_notice").replace("{count}", "1")
    );
    assert!(!visible(first));
    let _ = app.update(crate::app::Message::HiddenRestoreAll);
    assert!(visible(first));
    assert!(app.hidden.is_empty());

    let first_target = target(&app, first);
    let second_target = target(&app, second);
    app.hide_targets(&[first_target, second_target]).unwrap();
    assert_ne!(unsafe { DestroyWindow(second) }, 0);
    let _ = app.update(crate::app::Message::HiddenRestoreAll);
    assert!(visible(first));
    assert!(!alive(second));
    assert_eq!(app.hidden.active_count(), 0);
    assert_eq!(
        app.hidden.get(second).unwrap().failure,
        Some(RestoreFailure::Gone)
    );
    assert!(app.hidden.contains(second));
    assert!(app.status.contains(
        &app.tr("hidden_restore_result")
            .replace("{count}", "1")
            .replace("{failed}", "1")
    ));
    assert!(app.status.contains(&app.tr("hide_item_gone")));
    let report = app.status.clone();
    let _ = app.update(Message::DesktopWindowListChanged);
    assert_eq!(app.status, report);
}

fn show_moved(hwnd: usize) -> crate::model::WindowPlacement {
    unsafe {
        ShowWindow(hwnd, 4); // SW_SHOWNOACTIVATE
        assert_ne!(SetWindowPos(hwnd, 0, 146, 122, 440, 300, 0x14), 0);
    }
    assert!(visible(hwnd));
    win32::window_placement(hwnd).unwrap()
}

pub(super) fn next_watch_event(
    watcher: &mut iced::futures::channel::mpsc::Receiver<Message>,
) -> Message {
    use std::time::{Duration, Instant};
    use windows::Win32::UI::WindowsAndMessaging::{PeekMessageW, MSG, PM_NOREMOVE};
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        // GetWindowText on the watcher thread sends WM_GETTEXT to our same-process fixtures.
        unsafe {
            let _ = PeekMessageW(&mut MSG::default(), None, 0, 0, PM_NOREMOVE);
        }
        if let Ok(message) = watcher.try_recv() {
            return message;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("No desktop watcher event");
}

fn assert_hidden(app: &App, hwnds: &[usize]) {
    let handles = |entries: Vec<crate::hidden::HiddenWindow>| {
        entries
            .into_iter()
            .map(|entry| entry.hwnd)
            .collect::<Vec<_>>()
    };
    assert_eq!(app.hidden.active_count(), hwnds.len());
    assert_eq!(handles(app.hidden.list()), hwnds);
    assert_eq!(handles(HiddenStore::load().unwrap().list()), hwnds);
    let (ids, _) = tray::test_hidden_menu();
    assert_eq!(ids.iter().map(|id| id.hwnd).collect::<Vec<_>>(), hwnds);
    assert!(hwnds.iter().all(|hwnd| !visible(*hwnd)));
    if !hwnds.is_empty() {
        assert_eq!(tray::test_next_event(), Some(TrayEvent::ReconcileHidden));
    }
}

#[test]
#[ignore = "requires a private Windows desktop with disposable fixtures"]
fn desktop_hidden_immediate_rehide_delayed_show_and_tray_restore() {
    let _profile = IsolatedSettings::new();
    let (mut app, [first, second]) = desktop_list();
    let _first = OwnedWindow(first);
    let _second = OwnedWindow(second);
    let a = target(&app, first);
    let b = target(&app, second);
    app.hide_targets(&[a]).unwrap();
    let _ = app.update(Message::ShowHiddenPanel(true));
    let old = app.hidden.get(first).unwrap().id();
    let _ = app.update(Message::HiddenPress(old));
    assert_eq!(app.hidden_selected_targets(), [first]);
    let (_, old_command) = tray::test_hidden_menu();
    let delayed = tray::test_next_event().unwrap();
    let moved = show_moved(first);
    // No desktop tick between the application's show and the second hide.
    app.hide_targets(&[a]).unwrap();
    let current = app.hidden.get(first).unwrap().id();
    assert_ne!(old, current);
    assert_eq!(app.hidden.get(first).unwrap().rect, moved.rect);
    assert_eq!(app.hidden_selected_count(), 0);
    assert!(app.hidden_has_undo());
    app.hide_targets(&[a, a]).unwrap();
    assert_eq!(app.hidden.get(first).unwrap().id(), current);
    let _ = app.update(Message::Tray(delayed));
    let _ = app.update(Message::Tray(old_command.unwrap()));
    let _ = app.update(Message::HiddenPress(old));
    assert_eq!(app.hidden_selected_count(), 0);
    assert_eq!(app.last_hidden, [current]);
    assert_hidden(&app, &[first]);
    let _ = app.update(Message::HiddenPress(current));
    app.ignore_rules = crate::ignore::parse_rules("title:MenuFixture0");
    assert!(!tray::hidden_changed());
    let mut watcher = WatchDesktop::new(&app).run();
    assert!(matches!(
        next_watch_event(&mut watcher),
        Message::DesktopBaseline(_)
    ));
    unsafe { ShowWindow(first, 4) };
    let observed = next_watch_event(&mut watcher);
    assert!(matches!(observed, Message::ReconcileHidden));
    drop(watcher);
    let _ = app.update(observed);
    assert_hidden(&app, &[]);
    assert!(visible(first) && app.hidden_panel);
    assert!(!app.hidden_has_undo());
    assert_eq!(app.hidden_selected_count(), 0);
    app.hide_targets(&[a, b]).unwrap();
    app.suspend_manager();
    let moved = show_moved(first);
    let _ = app.update(Message::ReconcileHidden);
    assert_eq!(app.hidden.active_count(), 2, "ordinary watcher is paused");
    let (ids, restore) = tray::test_hidden_menu();
    assert_eq!(ids, [app.hidden.get(second).unwrap().id()]);
    let _ = app.update(Message::Tray(tray::test_next_event().unwrap()));
    assert_hidden(&app, &[second]);
    assert_eq!(app.last_hidden, ids);
    let _ = app.update(Message::Tray(restore.unwrap()));
    assert!(visible(second) && app.hidden());
    assert_eq!(
        app.status.contains(app.tr("activation_failed")),
        !win32::is_foreground(second)
    );
    assert_eq!(win32::window_placement(first), Some(moved));
    assert_hidden(&app, &[]);
    assert!(!app.hidden_has_undo());
    let report = app.status.clone();
    app.manager_hwnd = first;
    let _ = app.update(Message::Tray(TrayEvent::Show));
    assert!(!app.hidden());
    assert!(
        app.status.contains(&report),
        "lost tray result: {}",
        app.status
    );
}

#[test]
#[ignore = "requires a private Windows desktop with disposable fixtures"]
fn desktop_hidden_exit_and_startup_skip_externally_visible_windows() {
    let _profile = IsolatedSettings::new();
    let (mut app, [first, second]) = desktop_list();
    let _first = OwnedWindow(first);
    let _second = OwnedWindow(second);
    let a = target(&app, first);
    let b = target(&app, second);
    app.hide_targets(&[a, b]).unwrap();
    let original = app.hidden.get(first).unwrap().clone();
    show_moved(first);
    unsafe { ShowWindow(first, 3) }; // SW_SHOWMAXIMIZED
    let maximized = win32::window_placement(first).unwrap();
    assert_eq!(maximized.state, crate::model::WindowState::Maximized);
    let late = win32::restore_batch(std::slice::from_ref(&original), true);
    assert!(late.restored.is_empty() && late.failed.is_empty());
    assert_eq!(late.already_visible, [original.id()]);
    assert_eq!(win32::window_placement(first), Some(maximized));
    app.restore_hidden_on_exit();
    assert_eq!(win32::window_placement(first), Some(maximized));
    assert!(visible(second));
    assert_eq!(
        std::fs::read_to_string(crate::hidden::path()).unwrap(),
        "session=clean\n"
    );
    unsafe { ShowWindow(first, 9) }; // SW_RESTORE
    app.hide_targets(&[a, b]).unwrap();
    let moved = show_moved(first);
    let mut reopened = App::startup(&[]);
    assert!(reopened.hidden_panel);
    assert!(reopened
        .status
        .contains(&reopened.tr("hidden_crash_notice").replace("{count}", "1")));
    assert_eq!(win32::window_placement(first), Some(moved));
    assert_hidden(&reopened, &[second]);
    show_moved(second);
    reopened = App::startup(&[]);
    assert!(!reopened.hidden_panel);
    assert!(!HiddenStore::load().unwrap().crashed_with_hidden_windows());
    assert_hidden(&reopened, &[]);
    reopened.hide_targets(&[a]).unwrap();
    let moved = show_moved(first);
    let _ = reopened.update(Message::UndoHidden);
    assert_eq!(win32::window_placement(first), Some(moved));
    assert_hidden(&reopened, &[]);
    reopened.manager_hwnd = second;
    reopened.hide_targets(&[a]).unwrap();
    reopened.suspend_manager();
    let moved = show_moved(first);
    let _ = reopened.update(Message::Tray(TrayEvent::Show));
    assert!(!reopened.hidden());
    assert_eq!(win32::window_placement(first), Some(moved));
    assert_hidden(&reopened, &[]);
}

#[test]
#[ignore = "requires a private Windows desktop with disposable fixtures"]
fn desktop_hidden_save_failure_rolls_back_and_empty_ledger_retries() {
    let _profile = IsolatedSettings::new();
    let (mut app, [hwnd]) = desktop_list();
    let _window = OwnedWindow(hwnd);
    let a = target(&app, hwnd);
    let block = crate::hidden::path().with_extension("txt.tmp");
    std::fs::create_dir_all(&block).unwrap();
    assert!(app.hide_targets(&[a]).is_err());
    assert!(visible(hwnd) && app.hidden.is_empty());
    std::fs::remove_dir(&block).unwrap();
    app.hide_targets(&[a]).unwrap();
    use std::os::windows::fs::OpenOptionsExt;
    let locked = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(crate::hidden::path())
        .unwrap();
    app = App::startup(&[]);
    assert!(app.hidden_error.is_some());
    assert!(app.hide_targets(&[a]).is_err());
    drop(locked);
    assert!(HiddenStore::load().unwrap().contains(hwnd));
    let _ = app.update(Message::ReconcileHidden);
    assert!(app.hidden_panel && app.hidden_error.is_none());
    assert_hidden(&app, &[hwnd]);
    std::fs::create_dir(&block).unwrap();
    let moved = show_moved(hwnd);
    let _ = app.update(Message::ShowHiddenPanel(true));
    assert!(app.hidden_error.is_some());
    assert!(app.hidden.is_empty() && app.hidden_selected.is_empty());
    assert!(HiddenStore::load().unwrap().contains(hwnd));
    assert!(tray::hidden_changed());
    std::fs::remove_dir(&block).unwrap();
    let _ = app.update(Message::ReconcileHidden);
    assert!(app.hidden_error.is_none());
    assert!(!tray::hidden_changed());
    assert_hidden(&app, &[]);
    assert_eq!(win32::window_placement(hwnd), Some(moved));
}

#[test]
#[ignore = "requires a private Windows desktop with disposable fixtures"]
fn desktop_hidden_read_retry_and_title_conflict_preserve_evidence() {
    let _profile = IsolatedSettings::new();
    let (mut app, [hwnd]) = desktop_list();
    let _window = OwnedWindow(hwnd);
    let a = target(&app, hwnd);
    let title = |value: &str| {
        let wide: Vec<_> = value.encode_utf16().chain([0]).collect();
        assert_ne!(unsafe { SetWindowTextW(hwnd, wide.as_ptr()) }, 0);
    };
    app.hide_targets(&[a]).unwrap();
    let id = app.hidden.get(hwnd).unwrap().id();
    title("");
    app.reconcile_hidden();
    assert_eq!(
        app.hidden.get(hwnd).unwrap().failure,
        Some(RestoreFailure::Unreadable)
    );
    assert_eq!(app.hidden.active_count(), 0);
    assert_eq!(HiddenStore::load().unwrap().active_count(), 0);
    assert!(!visible(hwnd));
    title("MenuFixture0");
    assert!(tray::hidden_changed());
    app.reconcile_hidden();
    assert_eq!(app.hidden.get(hwnd).unwrap().id(), id);
    assert_hidden(&app, &[hwnd]);
    assert!(app.hidden_has_undo());
    assert_hidden(&app, &[hwnd]);
    title("Renamed");
    let moved = show_moved(hwnd);
    assert!(app.hide_targets(&[a]).is_err());
    assert!(!app.hidden_has_undo());
    assert_hidden(&app, &[]);
    title("MenuFixture0");
    app.restore_hidden_on_exit();
    let reopened = App::startup(&[]);
    assert!(!reopened.hidden_panel);
    assert_eq!(
        reopened.hidden.get(hwnd).unwrap().failure,
        Some(RestoreFailure::Identity(
            crate::hidden::IdentityError::Changed
        ))
    );
    assert_eq!(win32::window_placement(hwnd), Some(moved));
}
