use super::*;
use crate::templates::LayoutTemplate;

#[test]
#[ignore = "requires a private Windows desktop with disposable fixtures"]
fn desktop_batch_move_waits_for_confirmation_and_undoes_every_window() {
    let (mut app, handles) = desktop_list::<3>();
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
