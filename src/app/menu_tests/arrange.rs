use super::menu_tests::sample;
use super::*;
use crate::model::{Rect, WindowState};
use crate::templates::{ArrangeMode, ArrangeSkipReason, LayoutTemplate};

fn add_window(app: &mut App, hwnd: usize, screen: usize, rect: Rect) {
    app.windows.push(WindowInfo {
        hwnd,
        title: format!("Fixture {hwnd}"),
        screen,
        rect,
        ..app.windows[0].clone()
    });
}

fn select_all(app: &mut App, handles: &[usize]) {
    let _ = app.update(Message::ListPress(handles[0]));
    let _ = app.update(Message::ControlPressed(true));
    for hwnd in &handles[1..] {
        let _ = app.update(Message::ListPress(*hwnd));
    }
    let _ = app.update(Message::ControlPressed(false));
}

#[test]
fn arrange_current_screen_previews_participants_and_skipped_reasons() {
    let mut app = sample();
    let rect = app.windows[0].rect;
    for hwnd in [33, 44, 55, 66, 77, 88] {
        add_window(&mut app, hwnd, 0, rect);
    }
    app.windows[1].state = WindowState::Minimized;
    app.windows[2].topmost = true;
    let _ = app.update(Message::ListPress(11));
    let before = app.windows.clone();

    let _ = app.update(Message::ArrangeCurrentPreview(LayoutTemplate::Cascade));
    let preview = app.arrange_preview.as_ref().expect("preview");
    assert_eq!(preview.mode, ArrangeMode::CurrentScreen);
    assert_eq!(preview.template, LayoutTemplate::Cascade);
    assert_eq!(preview.screen, 0);
    assert_eq!(preview.participants.len(), 6);
    assert!(preview
        .skipped
        .iter()
        .any(|item| item.hwnd == 22 && item.reason == ArrangeSkipReason::Minimized));
    assert!(preview
        .skipped
        .iter()
        .any(|item| item.hwnd == 33 && item.reason == ArrangeSkipReason::Topmost));
    assert_eq!(app.windows, before, "preview must not move windows");
    assert_eq!(app.status, app.tr("arrange_preview_ready"));
}

#[test]
fn arrange_selected_windows_preview_can_switch_target_screen() {
    let mut app = sample();
    app.screens[1].rect = Rect {
        left: 960,
        top: 0,
        right: 1920,
        bottom: 640,
    };
    add_window(
        &mut app,
        33,
        1,
        Rect {
            left: 1000,
            top: 40,
            right: 1400,
            bottom: 340,
        },
    );
    select_all(&mut app, &[11, 22, 33]);
    let _ = app.update(Message::ArrangeSelectedPreview(LayoutTemplate::Stack));
    let preview = app.arrange_preview.as_ref().expect("preview");
    assert_eq!(preview.mode, ArrangeMode::Selected);
    assert_eq!(preview.screen, 1);
    assert_eq!(preview.participants.len(), 3);
    assert!(preview
        .rects
        .iter()
        .all(|rect| rect.left >= 960 && rect.right <= 1920));

    let _ = app.update(Message::ArrangeScreen(0));
    let preview = app.arrange_preview.as_ref().expect("preview");
    assert_eq!(preview.screen, 0);
    assert_eq!(preview.participants.len(), 3);
    assert!(preview
        .rects
        .iter()
        .all(|rect| rect.left >= 0 && rect.right <= 960));
}

#[test]
fn arrange_preview_reports_windows_that_do_not_fit() {
    let mut app = sample();
    let rect = app.windows[0].rect;
    for hwnd in [33, 44, 55, 66] {
        add_window(&mut app, hwnd, 0, rect);
    }
    let _ = app.update(Message::ListPress(11));
    let _ = app.update(Message::ArrangeCurrentPreview(LayoutTemplate::Stack));
    let preview = app.arrange_preview.as_ref().expect("preview");
    assert_eq!(preview.participants.len(), 3);
    assert_eq!(preview.skipped.len(), 3);
    assert!(preview
        .skipped
        .iter()
        .all(|item| item.reason == ArrangeSkipReason::NoRoom));
}

#[test]
fn arrange_preview_cancels_on_escape_and_rejects_changed_state() {
    use shortcuts::Shortcut;
    let mut app = sample();
    let _ = app.update(Message::ListPress(11));
    app.query = "Fixture".into();
    let _ = app.update(Message::ArrangeCurrentPreview(LayoutTemplate::Cascade));
    assert!(app.arrange_preview.is_some());
    let _ = app.handle_shortcut(Shortcut::Escape, true);
    assert!(app.arrange_preview.is_none());
    assert_eq!(app.query, "Fixture");

    let _ = app.update(Message::ArrangeCurrentPreview(LayoutTemplate::Cascade));
    app.windows[1].state = WindowState::Minimized;
    let before = app.windows.clone();
    let _ = app.update(Message::ConfirmArrange);
    assert!(app.arrange_preview.is_none());
    assert_eq!(app.windows, before);
    assert_eq!(app.status, app.tr("arrange_preview_changed"));
}

#[test]
fn arrange_shortcuts_do_not_run_while_a_preview_is_pending() {
    use shortcuts::Shortcut;
    let mut app = sample();
    let _ = app.update(Message::ListPress(11));
    let _ = app.update(Message::ArrangeCurrentPreview(LayoutTemplate::Cascade));
    let before = app.windows.clone();
    let _ = app.handle_shortcut(Shortcut::MoveToCursor, true);
    assert_eq!(app.windows, before);
    assert!(app.arrange_preview.is_some());
}

#[test]
#[ignore = "requires a private Windows desktop with disposable fixtures"]
fn desktop_confirm_rejects_a_newly_ignored_target_before_moving_any_window() {
    let (mut app, handles) = desktop_list::<2>();
    let before = handles.map(win32::window_placement);
    app.ignore_rules = parse_rules("title:skipped");
    select_all(&mut app, &handles);
    for arrange in [false, true] {
        let rename = |title: &str| {
            #[link(name = "user32")]
            extern "system" {
                fn SetWindowTextW(hwnd: usize, title: *const u16) -> i32;
            }
            let title: Vec<_> = title.encode_utf16().chain([0]).collect();
            assert_ne!(unsafe { SetWindowTextW(handles[1], title.as_ptr()) }, 0);
        };
        rename(&app.windows[1].title);
        let _ = app.update(if arrange {
            Message::ArrangeSelectedPreview(LayoutTemplate::Stack)
        } else {
            Message::BatchMovePreview(0)
        });
        assert!(app.arrange_preview.is_some() || app.batch_preview().is_some());
        rename("Skipped while previewing");
        let _ = app.update(if arrange {
            Message::ConfirmArrange
        } else {
            Message::ConfirmBatch
        });
        assert_eq!(handles.map(win32::window_placement), before);
        assert!(app.last_move.is_none());
        assert!(!app.status.is_empty());
    }
    for hwnd in handles {
        destroy_fixture(hwnd);
    }
}

#[test]
#[ignore = "requires a private Windows desktop with disposable fixtures"]
fn desktop_confirm_rejects_a_changed_placement_before_the_watch_event() {
    let (mut app, handles) = desktop_list::<2>();
    select_all(&mut app, &handles);
    let _ = app.update(Message::ArrangeSelectedPreview(LayoutTemplate::Stack));
    assert!(app.arrange_preview.is_some());
    win32::move_window_to_screen(handles[1], 0, &app.screens).unwrap();
    let before = handles.map(win32::window_placement);
    assert_ne!(before[1].unwrap().rect, app.windows[1].rect);
    let _ = app.update(Message::ConfirmArrange);
    assert_eq!(handles.map(win32::window_placement), before);
    assert!(app.last_move.is_none());
    for hwnd in handles {
        destroy_fixture(hwnd);
    }
}

#[test]
fn shift_range_selection_cancels_arrange_preview_and_selects_range() {
    let mut app = sample();
    let rect = app.windows[0].rect;
    add_window(&mut app, 33, 0, rect);
    app.select_window(11, false);
    let _ = app.update(Message::ArrangeCurrentPreview(LayoutTemplate::Cascade));
    assert!(app.arrange_preview.is_some());
    let _ = app.update(Message::ListRangeSelect(33, true, false));
    assert!(app.arrange_preview.is_none());
    assert_eq!(app.selected_handles(), [11, 22, 33]);
    let _ = app.update(Message::ArrangeSelectedPreview(LayoutTemplate::Cascade));
    let preview = app.arrange_preview.as_ref().expect("preview");
    assert_eq!(preview.participants.len(), 3);
}
