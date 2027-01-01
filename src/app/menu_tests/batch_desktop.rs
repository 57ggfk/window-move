use super::*;
use crate::templates::LayoutTemplate;

/// Every desktop test writes real settings, so each one needs its own profile.
macro_rules! isolated_desktop_list {
    ($count:literal) => {{
        let profile = IsolatedSettings::new();
        let (app, handles) = desktop_list::<$count>();
        (app, handles, profile)
    }};
}

#[test]
#[ignore = "requires a private Windows desktop with disposable fixtures"]
fn desktop_batch_move_waits_for_confirmation_and_undoes_every_window() {
    let (mut app, handles, _profile) = isolated_desktop_list!(3);
    let before: Vec<_> = handles
        .iter()
        .map(|hwnd| win32::window_placement(*hwnd).unwrap())
        .collect();
    // Select two fixtures with Ctrl+click, then preview a move to screen 2.
    let _ = app.update(Message::ListPress(handles[0]));
    let _ = app.update(Message::ControlPressed(true));
    let _ = app.update(Message::ListPress(handles[1]));
    let _ = app.update(Message::ControlPressed(false));
    assert!(app.is_batch_selection());
    let destination = app
        .screens
        .iter()
        .position(|screen| screen.monitor != before[0].monitor)
        .unwrap_or(0);
    let _ = app.update(Message::BatchMovePreview(destination));
    assert!(app.batch_preview().is_some());
    for (hwnd, placement) in handles.iter().zip(&before) {
        assert_eq!(
            win32::window_placement(*hwnd).unwrap(),
            *placement,
            "a preview must not move any window"
        );
    }
    // Cancel once to prove nothing moved, then preview and confirm.
    let _ = app.update(Message::CancelBatch);
    assert_eq!(win32::window_placement(handles[0]).unwrap(), before[0]);
    let _ = app.update(Message::BatchMovePreview(destination));
    let _ = app.update(Message::ConfirmBatch);
    assert!(app.batch_preview().is_none());
    assert!(app.last_move.is_some());
    let target_monitor = app.screens[destination].monitor;
    for hwnd in handles.iter().take(2) {
        let moved = win32::window_placement(*hwnd).unwrap();
        assert_eq!(moved.monitor, target_monitor, "window {hwnd} moved");
        assert_eq!(moved.state, before[0].state);
    }
    assert_eq!(
        win32::window_placement(handles[2]).unwrap(),
        before[2],
        "an unselected window is never touched"
    );
    let _ = app.handle_shortcut(shortcuts::Shortcut::UndoMove, true);
    for (hwnd, placement) in handles.iter().zip(&before) {
        assert_eq!(
            win32::window_placement(*hwnd).unwrap(),
            *placement,
            "undo {hwnd}"
        );
    }
    for hwnd in handles {
        destroy_fixture(hwnd);
    }
}

#[test]
#[ignore = "requires a private Windows desktop with disposable fixtures"]
fn desktop_template_maximized_single_requires_confirmation_and_preserves_undo() {
    let (mut app, [hwnd, other], _profile) = isolated_desktop_list!(2);
    let original = win32::window_placement(hwnd).unwrap();
    let target = app.windows[0].target();
    win32::apply_window_action(hwnd, WindowAction::ToggleTopmost).unwrap();
    win32::apply_window_action(hwnd, WindowAction::Maximize).unwrap();
    let maximized = win32::window_placement(hwnd).unwrap();
    assert!(maximized.topmost);
    let _ = app.sync_window(hwnd, Some(maximized));
    app.select_window(hwnd, false);
    let apply = Message::Run(target, Command::Template(LayoutTemplate::RightHalf));
    let _ = app.update(apply.clone());
    let preview = app.batch_preview().expect("restore preview");
    assert_eq!(preview.windows.len(), 1);
    assert!(preview.windows[0].restores_maximized);
    assert!(preview.skipped.is_empty());
    let expected = preview.windows[0].rect;
    let area = crate::templates::work_area(&app.screens[preview.windows[0].screen]);
    assert_eq!(
        expected,
        Rect {
            left: area.left + area.width() / 2,
            ..area
        }
    );
    assert_eq!(win32::window_placement(hwnd), Some(maximized));
    let _ = app.handle_shortcut(shortcuts::Shortcut::Escape, true);
    assert!(app.batch_preview().is_none());
    assert!(app.last_move.is_none());
    assert_eq!(win32::window_placement(hwnd), Some(maximized));
    let _ = app.update(apply);
    let order = win32::window_z_order(&app.windows);
    let _ = app.update(Message::ConfirmBatch);
    let after = win32::window_placement(hwnd).unwrap();
    assert_eq!(after.state, WindowState::Normal);
    assert_eq!(after.rect, expected);
    assert!(after.topmost);
    assert_eq!(win32::window_z_order(&app.windows), order);
    let _ = app.handle_shortcut(shortcuts::Shortcut::UndoMove, true);
    assert_eq!(win32::window_placement(hwnd), Some(maximized));
    assert_eq!(win32::window_z_order(&app.windows), order);
    // Centering never restores a maximized window on its own.
    let _ = app.update(Message::Run(
        target,
        Command::Template(LayoutTemplate::Center),
    ));
    assert!(app.batch_preview().is_none());
    assert_eq!(
        app.status,
        app.tr("template_skipped")
            .replace("{reason}", app.tr("template_skip_maximized"))
    );
    assert_eq!(win32::window_placement(hwnd), Some(maximized));
    win32::apply_window_action(hwnd, WindowAction::Restore).unwrap();
    let restored = win32::window_placement(hwnd).unwrap();
    assert_eq!(restored.rect, original.rect);
    assert_eq!(restored.state, original.state);
    assert!(restored.topmost);
    win32::apply_window_action(hwnd, WindowAction::ToggleTopmost).unwrap();
    assert_eq!(win32::window_placement(hwnd), Some(original));
    destroy_fixture(other);
    destroy_fixture(hwnd);
}

#[test]
#[ignore = "requires a private Windows desktop with disposable fixtures"]
fn desktop_template_fills_a_resizable_window_and_undoes_the_resize() {
    let (mut app, [hwnd, other], _profile) = isolated_desktop_list!(2);
    let before = win32::window_placement(hwnd).unwrap();
    let target = app.windows[0].target();
    app.select_window(hwnd, false);
    for template in menu::SINGLE_TEMPLATES {
        let _ = app.update(Message::Run(target, Command::Template(template)));
        assert!(
            app.batch_preview().is_none(),
            "{template:?} needs no preview"
        );
        let placed = win32::window_placement(hwnd).unwrap();
        let screen = app
            .screens
            .iter()
            .find(|screen| screen.monitor == before.monitor)
            .unwrap();
        let area = crate::templates::work_area(screen);
        if template == LayoutTemplate::Center {
            assert_eq!(
                (placed.rect.width(), placed.rect.height()),
                (before.rect.width(), before.rect.height())
            );
            // An odd remainder cannot be split, so the center may sit one pixel off.
            assert!(
                (placed.rect.left + placed.rect.right - area.left - area.right).abs() <= 1,
                "{template:?} horizontal center"
            );
            assert!(
                (placed.rect.top + placed.rect.bottom - area.top - area.bottom).abs() <= 1,
                "{template:?} vertical center"
            );
        } else {
            let half = matches!(
                template,
                LayoutTemplate::LeftHalf | LayoutTemplate::RightHalf
            );
            let right = matches!(
                template,
                LayoutTemplate::RightHalf
                    | LayoutTemplate::QuadrantTopRight
                    | LayoutTemplate::QuadrantBottomRight
            );
            let bottom = matches!(
                template,
                LayoutTemplate::QuadrantBottomLeft | LayoutTemplate::QuadrantBottomRight
            );
            assert_eq!(
                placed.rect.width(),
                if right {
                    area.width() - area.width() / 2
                } else {
                    area.width() / 2
                },
                "{template:?} width"
            );
            assert_eq!(
                placed.rect.height(),
                if half {
                    area.height()
                } else if bottom {
                    area.height() - area.height() / 2
                } else {
                    area.height() / 2
                },
                "{template:?} height"
            );
            assert!(placed.rect.left >= area.left && placed.rect.right <= area.right);
            assert!(placed.rect.top >= area.top && placed.rect.bottom <= area.bottom);
        }
        let _ = app.update(Message::UndoMove);
        assert_eq!(win32::window_placement(hwnd), Some(before), "{template:?}");
    }
    assert_eq!(
        win32::window_placement(other).unwrap().rect,
        app.windows[1].rect
    );
    destroy_fixture(other);
    destroy_fixture(hwnd);
}

#[test]
#[ignore = "requires a private Windows desktop with disposable fixtures"]
fn desktop_template_mixed_batch_skips_minimized_and_aligns_fixed() {
    #[link(name = "user32")]
    extern "system" {
        fn SetWindowLongW(hwnd: usize, index: i32, value: i32) -> i32;
    }
    let (mut app, handles, _profile) = isolated_desktop_list!(4);
    let [normal, fixed, zoom, mini] = handles;
    // Drop WS_THICKFRAME so the second fixture cannot be resized.
    assert_ne!(unsafe { SetWindowLongW(fixed, -16, 0x10cb0000) }, 0);
    win32::apply_window_action(zoom, WindowAction::Maximize).unwrap();
    win32::apply_window_action(mini, WindowAction::Minimize).unwrap();
    let positions = || handles.map(|h| win32::window_placement(h).unwrap());
    let before = positions();
    for hwnd in handles {
        let _ = app.sync_window(hwnd, win32::window_placement(hwnd));
        app.select_window(hwnd, hwnd != normal);
    }
    for template in menu::SINGLE_TEMPLATES {
        let _ = app.update(Message::BatchTemplatePreview(template));
        let preview = app.batch_preview().expect("mixed preview");
        let center = template == LayoutTemplate::Center;
        assert_eq!(preview.windows.len(), if center { 2 } else { 3 });
        assert_eq!(preview.skipped.len(), if center { 2 } else { 1 });
        let planned = preview.windows.clone();
        assert_eq!(positions(), before, "{template:?} preview must not move");
        let _ = app.update(Message::ConfirmBatch);
        let after = positions();
        assert_eq!(after[3], before[3], "a minimized window is never moved");
        if center {
            assert_eq!(after[2], before[2], "centering skips a maximized window");
        }
        for item in &planned {
            let moved = win32::window_placement(item.target.hwnd).unwrap();
            assert_eq!(moved.rect, item.rect, "{template:?} {}", item.title);
            assert_eq!(moved.state, WindowState::Normal);
        }
        let screen = app
            .screens
            .iter()
            .find(|screen| screen.monitor == before[1].monitor)
            .unwrap();
        let area = crate::templates::work_area(screen);
        let rect = after[1].rect;
        assert_eq!(
            (rect.width(), rect.height()),
            (before[1].rect.width(), before[1].rect.height()),
            "a fixed window keeps its size"
        );
        if template == LayoutTemplate::QuadrantBottomRight {
            assert_eq!((rect.right, rect.bottom), (area.right, area.bottom));
        }
        if template == LayoutTemplate::LeftHalf {
            assert_eq!(rect.left, area.left);
        }
        let _ = app.update(Message::UndoMove);
        assert_eq!(positions(), before, "{template:?} undo");
    }
    for hwnd in handles {
        destroy_fixture(hwnd);
    }
}

#[test]
#[ignore = "requires a private Windows desktop with disposable fixtures"]
fn desktop_batch_template_and_restore_apply_to_every_selected_window() {
    let (mut app, handles) = desktop_list::<3>();
    let before: Vec<_> = handles
        .iter()
        .map(|hwnd| win32::window_placement(*hwnd).unwrap())
        .collect();
    let _ = app.update(Message::ListPress(handles[0]));
    let _ = app.update(Message::ControlPressed(true));
    let _ = app.update(Message::ListPress(handles[2]));
    let _ = app.update(Message::ControlPressed(false));
    let _ = app.update(Message::BatchTemplatePreview(LayoutTemplate::LeftHalf));
    let preview = app.batch_preview().expect("preview");
    assert_eq!(preview.windows.len(), 2);
    // Both windows receive the same slot, so they overlap exactly after the move.
    assert_eq!(preview.windows[0].rect, preview.windows[1].rect);
    let expected = preview.windows[0].rect;
    let _ = app.update(Message::ConfirmBatch);
    for hwnd in [handles[0], handles[2]] {
        let moved = win32::window_placement(hwnd).unwrap();
        assert_eq!(moved.rect, expected, "template applied to {hwnd}");
    }
    assert_eq!(win32::window_placement(handles[1]).unwrap(), before[1]);
    let _ = app.update(Message::UndoMove);
    for (hwnd, placement) in handles.iter().zip(&before) {
        assert_eq!(win32::window_placement(*hwnd).unwrap(), *placement);
    }

    // Save, move one window by hand, then restore the saved layout.
    let _ = app.update(Message::SaveLayoutPreview);
    assert!(app.multi_select.layout_snapshot.is_some());
    let _ = win32::move_window(handles[1], 200, 200);
    let shifted = win32::window_placement(handles[1]).unwrap();
    assert_ne!(shifted.rect, before[1].rect);
    let _ = app.update(Message::RestoreLayoutPreview);
    let preview = app.batch_preview().expect("restore preview");
    assert_eq!(preview.windows.len(), 3);
    assert!(preview.unresolved.is_empty());
    let _ = app.update(Message::ConfirmBatch);
    assert_eq!(
        win32::window_placement(handles[1]).unwrap().rect,
        before[1].rect,
        "restore returns the window to its saved rectangle"
    );
    let _ = app.update(Message::UndoMove);
    assert_eq!(win32::window_placement(handles[1]).unwrap(), shifted);
    for hwnd in handles {
        destroy_fixture(hwnd);
    }
}

#[test]
#[ignore = "requires a private Windows desktop with disposable fixtures"]
fn desktop_shift_range_and_dragging_a_selected_row_keep_the_batch() {
    let (mut app, handles) = desktop_list::<4>();
    let rows: Vec<usize> = app
        .window_groups()
        .into_iter()
        .flat_map(|(_, windows)| windows)
        .map(|window| window.hwnd)
        .collect();
    assert_eq!(rows.len(), handles.len());
    let before: Vec<_> = handles
        .iter()
        .map(|hwnd| win32::window_placement(*hwnd).unwrap())
        .collect();

    let _ = app.update(Message::ListRangeSelect(rows[0], false, false));
    let _ = app.update(Message::ListRangeSelect(rows[2], true, false));
    let mut expected: Vec<usize> = rows[..=2].to_vec();
    expected.sort_unstable();
    assert_eq!(app.selected_handles(), expected);
    let _ = app.update(Message::ListRangeSelect(rows[1], true, false));
    let mut shrunk = rows[..=1].to_vec();
    shrunk.sort_unstable();
    assert_eq!(app.selected_handles(), shrunk);
    let _ = app.update(Message::ListRangeSelect(rows[2], true, false));
    assert_eq!(app.selected_handles(), expected);

    app.list_bounds = iced::Rectangle::with_size(Size::new(840., 650.));
    let _ = app.update(Message::ListDragStart(rows[1], 100., 100.));
    assert_eq!(app.selected_handles(), expected);
    let _ = app.update(Message::ListDragMove(140., 100.));
    let destination = if app.screens.len() > 1 { 1 } else { 0 };
    let target = if let Some(panel) = app.list_drag_panel.clone() {
        let card = panel
            .cards
            .iter()
            .find(|card| card.screen == destination)
            .expect("destination screen card");
        let point = card.rect.center();
        let _ = app.update(Message::ListDragMove(point.x, point.y));
        app.drag.as_ref().unwrap().list_target.unwrap()
    } else {
        app.screens[destination].target()
    };
    let _ = app.update(Message::ListDropTarget(target));
    let preview = app.batch_preview().expect("batch preview after drag");
    assert_eq!(preview.windows.len(), 3);
    let previewed: Vec<usize> = preview
        .windows
        .iter()
        .map(|window| window.target.hwnd)
        .collect();
    assert_eq!(previewed, expected);
    let _ = app.update(Message::ConfirmBatch);
    for hwnd in rows.iter().take(3) {
        let moved = win32::window_placement(*hwnd).unwrap();
        assert_eq!(moved.monitor, app.screens[destination].monitor);
    }
    let untouched = handles
        .iter()
        .position(|hwnd| *hwnd == rows[3])
        .expect("fourth fixture");
    assert_eq!(
        win32::window_placement(rows[3]).unwrap(),
        before[untouched],
        "the fourth fixture stays where it was"
    );
    let _ = app.update(Message::UndoMove);
    for (hwnd, placement) in handles.iter().zip(&before) {
        assert_eq!(
            win32::window_placement(*hwnd).unwrap(),
            *placement,
            "undo {hwnd}"
        );
    }
    for hwnd in handles {
        destroy_fixture(hwnd);
    }
}
