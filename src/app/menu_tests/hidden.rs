use super::{desktop_list, IsolatedSettings};
use crate::hidden::{HiddenStore, RestoreFailure};
use crate::win32;

#[link(name = "user32")]
extern "system" {
    fn DestroyWindow(hwnd: usize) -> i32;
    fn IsWindow(hwnd: usize) -> i32;
    fn IsWindowVisible(hwnd: usize) -> i32;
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
        .unwrap_or_else(|| win32::hidden::read_identity(hwnd).unwrap().target())
}

#[test]
#[ignore = "requires a private Windows desktop with disposable fixtures"]
fn desktop_hidden_windows_survive_identity_checks_exit_and_partial_failure() {
    let _profile = IsolatedSettings::new();
    let (mut app, [first, second]) = desktop_list::<2>();
    let _first = OwnedWindow(first);
    let _second = OwnedWindow(second);
    let screens = app.screens.clone();
    let before_first = win32::window_placement(first).unwrap();

    let first_target = target(&app, first);
    app.hide_targets(&[first_target]).unwrap();
    assert!(!visible(first));
    assert_eq!(app.hidden.len(), 1);
    assert!(crate::hidden::path().exists());

    let stored = app.hidden.get(first).cloned().unwrap();
    let live = win32::hidden::read_identity(first).unwrap();
    assert_eq!(stored.verify_identity(&live), Ok(()));
    let mut tampered = stored.clone();
    tampered.title.push_str("-changed");
    assert!(matches!(
        win32::restore_hidden(&tampered, &screens, None, false),
        Err(RestoreFailure::Identity(_))
    ));
    assert!(!visible(first));
    app.ignore_rules =
        crate::ignore::parse_rules(&format!("window:{}|{}", stored.program, stored.title));

    let _ = app.update(crate::app::Message::HiddenRestore(first, false));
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
    let _ = app.update(crate::app::Message::HiddenRestoreToScreen(second, 0));
    assert!(visible(second));
    assert_eq!(
        win32::window_placement(second).unwrap().monitor,
        screens[0].monitor
    );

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
    app.hidden.mark_active();
    let loaded = HiddenStore::load();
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
    assert_eq!(app.hidden.len(), 1);
    assert!(app.hidden.contains(second));
    assert!(app.status.contains('1'));
    assert!(app.status.contains(&app.tr("hide_item_gone")));
}
