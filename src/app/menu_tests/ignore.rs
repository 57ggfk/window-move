use super::menu_tests::sample;
use super::*;
use crate::ignore::IgnoreRule;
use crate::templates::LayoutTemplate;

#[test]
fn context_menu_offers_ignore_actions_under_more_actions() {
    let mut app = sample();
    let _ = super::press_row(&mut app, 0, iced::mouse::Button::Right);
    assert!(app.menu.state.is_open());
    let menu = app.menu.state.menu();
    assert!(menu.item(MenuItem::MoreActions).is_some());
    assert!(menu.item(MenuItem::IgnoreWindow).is_some());
    assert!(menu.item(MenuItem::IgnoreApp).is_some());
}

#[test]
fn ignoring_a_window_removes_it_from_views_search_and_batch_selection() {
    let mut app = sample();
    app.select_window(11, false);
    app.select_window(22, true);
    let _ = app.update(Message::Query("Fixture".into()));
    let _ = app.add_ignore_rule(IgnoreRule::Window {
        program: "fixture".into(),
        title: "fixture 11".into(),
    });
    assert!(!app.windows.iter().any(|win| win.hwnd == 11));
    assert_eq!(app.selected_handles(), [22]);
    assert!(app
        .window_groups()
        .iter()
        .all(|(_, wins)| wins.iter().all(|win| win.hwnd != 11)));
    let _ = app.update(Message::Query("Fixture 11".into()));
    assert!(app.window_groups().is_empty());
    let _ = app.update(Message::Query(String::new()));
    assert_eq!(
        app.windows.iter().map(|win| win.hwnd).collect::<Vec<_>>(),
        vec![22]
    );
}

#[test]
fn ignoring_an_app_removes_only_that_app() {
    let mut app = sample();
    app.windows.push(WindowInfo {
        hwnd: 33,
        title: "Other".into(),
        program: "other.exe".into(),
        ..app.windows[0].clone()
    });
    let _ = app.add_ignore_rule(IgnoreRule::Program("fixture".into()));
    assert_eq!(
        app.windows
            .iter()
            .map(|win| (win.hwnd, win.program.as_str()))
            .collect::<Vec<_>>(),
        vec![(33, "other.exe")]
    );
    assert!(!app.add_ignore_rule(IgnoreRule::Program("fixture".into())));
}

#[test]
#[ignore = "requires a private Windows desktop with disposable fixtures"]
fn desktop_ignore_keeps_windows_visible_and_scopes_preview_and_undo() {
    let _profile = IsolatedSettings::new();
    let (mut app, [ignored, first, second]) = desktop_list::<3>();
    let targets: Vec<_> = [ignored, first, second]
        .iter()
        .map(|hwnd| {
            app.windows
                .iter()
                .find(|win| win.hwnd == *hwnd)
                .unwrap()
                .target()
        })
        .collect();
    let before_ignored = win32::window_placement(ignored).unwrap();
    let _ = app.ignore_target(targets[0], false);
    assert!(
        win32::window_placement(ignored).is_some(),
        "ignoring must not hide the real window"
    );
    assert!(!app.windows.iter().any(|win| win.hwnd == ignored));
    let saved = std::fs::read_to_string(crate::settings::path()).unwrap();
    assert!(saved.contains("ignore_rules=window:"));
    assert!(!saved.contains("exclude_rules="));

    let before_first = win32::window_placement(first).unwrap();
    let before_second = win32::window_placement(second).unwrap();
    let _ = app.update(Message::ListPress(first));
    let _ = app.update(Message::ControlPressed(true));
    let _ = app.update(Message::ListPress(second));
    let _ = app.update(Message::ControlPressed(false));

    let _ = app.update(Message::ArrangeCurrentPreview(LayoutTemplate::Cascade));
    assert!(app.arrange_preview.is_some());
    assert_eq!(
        win32::window_placement(first).unwrap(),
        before_first,
        "preview must not move any real window"
    );
    assert_eq!(
        win32::window_placement(second).unwrap(),
        before_second,
        "preview must not move any real window"
    );
    let _ = app.update(Message::CancelArrange);

    let _ = app.update(Message::ArrangeSelectedPreview(LayoutTemplate::Cascade));
    let preview = app.arrange_preview.as_ref().expect("preview");
    assert_eq!(preview.participants.len(), 2);
    assert!(preview
        .participants
        .iter()
        .all(|win| win.hwnd == first || win.hwnd == second));
    let _ = app.update(Message::ConfirmArrange);
    assert!(app.arrange_preview.is_none());
    let moved_first = win32::window_placement(first).unwrap();
    let moved_second = win32::window_placement(second).unwrap();
    assert_ne!(moved_first.rect, before_first.rect);
    assert_ne!(moved_second.rect, before_second.rect);
    assert_eq!(
        win32::window_placement(ignored).unwrap(),
        before_ignored,
        "the ignored window stays untouched"
    );
    let _ = app.update(Message::UndoMove);
    assert_eq!(win32::window_placement(first).unwrap(), before_first);
    assert_eq!(win32::window_placement(second).unwrap(), before_second);
    assert!(win32::window_placement(ignored).is_some());

    for hwnd in [ignored, first, second] {
        destroy_fixture(hwnd);
    }
}

#[test]
#[ignore = "requires a private desktop and a fresh LOCALAPPDATA under target"]
fn ignore_settings_center_lists_removes_and_persists_normalized_rules() {
    let _profile = IsolatedSettings::new();
    let mut app = sample();
    let _ = app.update(Message::IgnoreInput(
        "PROGRAM:Fixture; title:Secret; window:Editor.EXE|Draft Title; invalid".into(),
    ));
    let _ = app.update(Message::SaveIgnoreRules);
    assert_eq!(
        app.ignore_rules,
        vec![
            IgnoreRule::Program("fixture".into()),
            IgnoreRule::Title("secret".into()),
            IgnoreRule::Window {
                program: "editor.exe".into(),
                title: "draft title".into()
            }
        ]
    );
    let saved = std::fs::read_to_string(crate::settings::path()).unwrap();
    assert!(
        saved.contains("ignore_rules=program:fixture;title:secret;window:editor.exe|draft title\n")
    );
    assert!(!saved.contains("exclude_rules="));

    let _ = app.update(Message::RemoveIgnoreRule(IgnoreRule::Title(
        "secret".into(),
    )));
    assert_eq!(
        app.ignore_rules,
        vec![
            IgnoreRule::Program("fixture".into()),
            IgnoreRule::Window {
                program: "editor.exe".into(),
                title: "draft title".into()
            }
        ]
    );
    assert!(std::fs::read_to_string(crate::settings::path())
        .unwrap()
        .contains("ignore_rules=program:fixture;window:editor.exe|draft title\n"));

    let _ = app.update(Message::ClearIgnoreRules);
    assert!(app.ignore_rules.is_empty());
    assert!(std::fs::read_to_string(crate::settings::path())
        .unwrap()
        .contains("ignore_rules=\n"));
}
