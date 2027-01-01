use super::commands::Command;
use super::menu_tests::sample;
use super::multi_select::BatchKind;
use super::*;
use crate::model::{Rect, WindowAction, WindowState};
use crate::templates::LayoutTemplate;

fn three() -> App {
    let mut app = sample();
    app.windows.push(WindowInfo {
        hwnd: 33,
        title: "Fixture 33".into(),
        ..app.windows[0].clone()
    });
    app
}

fn select_two(app: &mut App) {
    let _ = app.update(Message::ListPress(11));
    app.control_pressed = true;
    let _ = app.update(Message::ControlPressed(true));
    let _ = app.update(Message::ListPress(22));
    let _ = app.update(Message::ControlPressed(false));
}

#[test]
fn single_template_route_never_restores_a_window_without_confirmation() {
    use crate::templates::{single_template_route, TemplateRoute, TemplateSkipReason};
    let partitions = [
        LayoutTemplate::LeftHalf,
        LayoutTemplate::RightHalf,
        LayoutTemplate::QuadrantTopLeft,
        LayoutTemplate::QuadrantTopRight,
        LayoutTemplate::QuadrantBottomLeft,
        LayoutTemplate::QuadrantBottomRight,
    ];
    for template in partitions {
        assert_eq!(
            single_template_route(WindowState::Normal, template),
            TemplateRoute::Apply
        );
        assert_eq!(
            single_template_route(WindowState::Maximized, template),
            TemplateRoute::Preview
        );
        assert_eq!(
            single_template_route(WindowState::Minimized, template),
            TemplateRoute::Skip(TemplateSkipReason::Minimized)
        );
    }
    assert_eq!(
        single_template_route(WindowState::Normal, LayoutTemplate::Center),
        TemplateRoute::Apply
    );
    assert_eq!(
        single_template_route(WindowState::Maximized, LayoutTemplate::Center),
        TemplateRoute::Skip(TemplateSkipReason::Maximized)
    );
    assert_eq!(
        single_template_route(WindowState::Minimized, LayoutTemplate::Center),
        TemplateRoute::Skip(TemplateSkipReason::Minimized)
    );
    for template in [LayoutTemplate::Cascade, LayoutTemplate::TileVertical] {
        for state in [
            WindowState::Normal,
            WindowState::Maximized,
            WindowState::Minimized,
        ] {
            assert!(matches!(
                single_template_route(state, template),
                TemplateRoute::Skip(_)
            ));
        }
    }
}

#[test]
fn a_single_template_preview_reports_an_unusable_restore_rectangle() {
    let mut app = three();
    let _ = app.update(Message::ListPress(11));
    app.windows[0].state = WindowState::Maximized;
    let before = app.windows.clone();
    // A synthetic handle has no restore rectangle, so nothing can be planned.
    app.preview_single_template(11, LayoutTemplate::LeftHalf);
    let preview = app.batch_preview().expect("preview with skip reason");
    assert!(preview.windows.is_empty());
    assert_eq!(preview.skipped.len(), 1);
    assert_eq!(
        preview.skipped[0].reason,
        crate::templates::TemplateSkipReason::InvalidBounds
    );
    assert_eq!(app.status, app.tr("template_preview_empty"));
    assert!(app.last_move.is_none());
    assert_eq!(app.windows, before);
    let _ = app.update(Message::ConfirmBatch);
    assert!(app.batch_preview().is_some());
    assert!(app.last_move.is_none());
    assert_eq!(app.windows, before);
}

#[test]
fn plain_click_selects_one_and_ctrl_click_toggles_the_set() {
    let mut app = three();
    let _ = app.update(Message::ListPress(11));
    assert_eq!(app.selected_handles(), [11]);
    assert!(!app.is_batch_selection());
    select_two(&mut app);
    assert_eq!(app.selected_handles(), [11, 22]);
    assert!(app.is_batch_selection());
    assert_eq!(app.selected, Some(22));
    // A second Ctrl+click on the same row removes it instead of duplicating it.
    let _ = app.update(Message::ControlPressed(true));
    let _ = app.update(Message::ListPress(22));
    assert_eq!(app.selected_handles(), [11]);
    assert!(!app.is_batch_selection());
    let _ = app.update(Message::ControlPressed(false));
    // A plain click collapses the set to that single window.
    let _ = app.update(Message::ListPress(33));
    assert_eq!(app.selected_handles(), [33]);
}

#[test]
fn right_click_keeps_a_selected_batch_and_offers_hide_selected() {
    let mut app = three();
    app.select_window(11, false);
    app.select_window(22, true);
    let _ = super::press_row(&mut app, 0, iced::mouse::Button::Right);
    assert!(app.menu.state.is_open());
    assert_eq!(app.selected_handles(), [11, 22]);
    let menu = app.menu.state.menu();
    assert!(menu.item(MenuItem::HideSelected).is_some());
    assert!(menu.item(MenuItem::Hide).is_none());

    super::press_row(&mut app, 2, iced::mouse::Button::Right);
    assert_eq!(app.selected_handles(), [33]);
    let menu = app.menu.state.menu();
    assert!(menu.item(MenuItem::Hide).is_some());
    assert!(menu.item(MenuItem::HideSelected).is_none());
}

#[test]
fn right_click_on_a_batch_previews_the_selected_screen() {
    let mut app = three();
    select_two(&mut app);
    super::press_row(&mut app, 0, iced::mouse::Button::Right);
    let screen = app.screens[0].target();
    let _ = app.update(super::activate(&app, Command::MoveToScreen(screen)));
    assert_eq!(app.batch_preview().expect("move preview").windows.len(), 2);
    assert_eq!(app.selected_handles(), [11, 22]);
    assert!(!app.menu.state.is_open());
    super::press_row(&mut app, 1, iced::mouse::Button::Right);
    assert!(app
        .menu
        .state
        .menu()
        .item(MenuItem::Command(Command::Center))
        .is_none());
}

#[test]
fn losing_focus_clears_ctrl_so_the_next_click_is_a_single_selection() {
    let mut app = three();
    let _ = app.update(Message::ControlPressed(true));
    let _ = app.update(Message::Blur);
    let _ = app.update(Message::ListPress(11));
    let _ = app.update(Message::ListPress(22));
    assert_eq!(app.selected_handles(), [22]);
}

#[test]
fn the_selection_survives_refresh_view_switches_and_query_changes() {
    let mut app = three();
    select_two(&mut app);
    let _ = app.update(Message::ViewChanged(toggle_group::Event::Toggle(
        ViewMode::Layout,
    )));
    assert_eq!(app.selected_handles(), [11, 22]);
    let _ = app.update(Message::ViewChanged(toggle_group::Event::Toggle(
        ViewMode::List,
    )));
    assert_eq!(app.selected_handles(), [11, 22]);
    let _ = app.update(Message::Query("Fixture".into()));
    assert_eq!(app.selected_handles(), [11, 22]);
    // A window that disappears is dropped from the set; the rest is kept.
    let _ = app.sync_window(11, None);
    assert_eq!(app.selected_handles(), [22]);
    assert!(!app.is_batch_selection());
}

#[test]
fn layout_press_extends_the_selection_like_the_list() {
    let mut app = three();
    app.view = App::new(&["layout".into()]).view;
    app.layout_viewport = Size::new(540.0, 300.0);
    let _ = app.update(Message::ControlPressed(true));
    let _ = app.update(Message::DragStart(11, 40.0, 40.0, 540.0, 300.0));
    let _ = app.update(Message::DragEnd);
    let _ = app.update(Message::DragStart(22, 40.0, 40.0, 540.0, 300.0));
    let _ = app.update(Message::DragEnd);
    assert_eq!(app.selected_handles(), [11, 22]);
    let _ = app.update(Message::ControlPressed(false));
    let _ = app.update(Message::DragStart(33, 40.0, 40.0, 540.0, 300.0));
    let _ = app.update(Message::DragEnd);
    assert_eq!(app.selected_handles(), [33]);
}

#[test]
fn single_selection_keeps_the_existing_single_window_commands() {
    let mut app = three();
    let _ = app.update(Message::ListPress(11));
    // The sidebar and the context menu still address exactly one window.
    assert!(!app.is_batch_selection());
    assert!(app.batch_preview().is_none());
    let stale = app.windows[0].target();
    app.windows[0].pid += 1;
    let _ = app.update(Message::Run(stale, Command::Action(WindowAction::Maximize)));
    assert!(app.status.contains("失效"));
    assert_eq!(app.selected, None);
    assert!(app.selected_handles().is_empty());
}

#[test]
fn batch_move_preview_requires_confirmation_and_cancel_moves_nothing() {
    let mut app = three();
    select_two(&mut app);
    let before = app.windows.clone();
    let _ = app.update(Message::BatchMovePreview(1));
    let preview = app.batch_preview().expect("preview");
    assert_eq!(preview.kind, BatchKind::Move);
    assert_eq!(preview.screen, 1);
    assert_eq!(preview.windows.len(), 2);
    assert_eq!(app.windows, before, "planning must not touch the model");
    assert_eq!(app.status, app.tr("batch_preview_ready"));
    let _ = app.update(Message::CancelBatch);
    assert!(app.batch_preview().is_none());
    assert_eq!(app.windows, before);
    assert!(app.status.is_empty());
}

#[test]
fn batch_move_reports_unusable_windows_before_creating_a_preview() {
    let mut app = three();
    app.windows[1].state = WindowState::Maximized;
    select_two(&mut app);
    let _ = app.update(Message::BatchMovePreview(0));
    assert!(app.batch_preview().is_none());
    assert_eq!(
        app.status,
        app.tr("batch_window_unusable").replace("{count}", "1")
    );
    let _ = app.update(Message::BatchMovePreview(7));
    assert_eq!(app.status, app.tr("batch_screen_invalid"));
    let mut single = three();
    let _ = single.update(Message::ListPress(11));
    let _ = single.update(Message::BatchMovePreview(0));
    assert_eq!(single.status, app.tr("batch_need_more"));
}

#[test]
fn batch_template_aligns_fixed_windows_and_reports_skipped_windows() {
    let mut app = three();
    for win in &mut app.windows {
        win.rect = Rect {
            left: 40,
            top: 40,
            right: 340,
            bottom: 240,
        };
    }
    app.windows[2].state = WindowState::Minimized;
    select_two(&mut app);
    let area = crate::templates::work_area(&app.screens[0]);
    // A synthetic handle has no sizing frame, so it keeps its size and aligns.
    for (template, right, bottom, half) in [
        (LayoutTemplate::LeftHalf, false, false, true),
        (LayoutTemplate::RightHalf, true, false, true),
        (LayoutTemplate::QuadrantTopLeft, false, false, false),
        (LayoutTemplate::QuadrantTopRight, true, false, false),
        (LayoutTemplate::QuadrantBottomLeft, false, true, false),
        (LayoutTemplate::QuadrantBottomRight, true, true, false),
    ] {
        let _ = app.update(Message::BatchTemplatePreview(template));
        let preview = app.batch_preview().expect("preview");
        assert_eq!(preview.kind, BatchKind::Template(template));
        assert_eq!(preview.windows.len(), 2);
        assert!(preview.skipped.is_empty());
        let rects: Vec<Rect> = preview.windows.iter().map(|win| win.rect).collect();
        assert_eq!(rects[0], rects[1], "same screen, same slot");
        let rect = rects[0];
        assert_eq!((rect.width(), rect.height()), (300, 200));
        assert_eq!(rect.left, if right { area.right - 300 } else { area.left });
        if half {
            assert_eq!(rect.top, area.top + (area.height() - 200) / 2);
        } else {
            assert_eq!(rect.top, if bottom { area.bottom - 200 } else { area.top });
        }
        let _ = app.update(Message::CancelBatch);
    }

    let _ = app.update(Message::BatchTemplatePreview(LayoutTemplate::Center));
    let preview = app.batch_preview().expect("center preview");
    let rect = preview.windows[0].rect;
    assert_eq!((rect.width(), rect.height()), (300, 200));
    assert_eq!(rect.left + rect.right, area.left + area.right);
    assert_eq!(rect.top + rect.bottom, area.top + area.bottom);
    let _ = app.update(Message::CancelBatch);

    // A minimized window is skipped with a reason instead of blocking the batch.
    app.select_window(33, true);
    let _ = app.update(Message::BatchTemplatePreview(LayoutTemplate::RightHalf));
    let preview = app.batch_preview().expect("preview with a skip");
    assert_eq!(preview.windows.len(), 2);
    assert_eq!(preview.skipped.len(), 1);
    assert_eq!(preview.skipped[0].hwnd, 33);
    assert_eq!(
        preview.skipped[0].reason,
        crate::templates::TemplateSkipReason::Minimized
    );
    let _ = app.update(Message::CancelBatch);
    let _ = app.update(Message::BatchTemplatePreview(LayoutTemplate::Cascade));
    assert!(app.batch_preview().is_none());
    assert_eq!(app.status, app.tr("batch_need_more"));
}

#[test]
fn save_layout_only_records_and_restore_previews_matching_windows() {
    let mut app = three();
    let _ = app.update(Message::ListPress(11));
    let _ = app.update(Message::RestoreLayoutPreview);
    assert_eq!(app.status, app.tr("layout_restore_missing"));
    let _ = app.update(Message::SaveLayoutPreview);
    assert_eq!(
        app.status,
        app.tr("layout_saved_preview").replace("{count}", "3")
    );
    assert!(app.batch_preview().is_none(), "saving never offers Execute");
    // Move a window, then restore: the preview shows the saved rectangle.
    app.windows[0].rect.left += 400;
    app.windows[0].rect.right += 400;
    let _ = app.update(Message::RestoreLayoutPreview);
    let preview = app.batch_preview().expect("preview");
    assert_eq!(preview.kind, BatchKind::Restore);
    assert_eq!(preview.windows.len(), 3);
    assert!(preview.unresolved.is_empty());
    let current = app.windows[0].rect;
    assert_ne!(preview.windows[0].rect, current);
    let _ = app.update(Message::CancelBatch);
    assert_eq!(app.windows[0].rect, current);
}

#[test]
fn restore_asks_the_user_to_resolve_duplicate_titles_and_skips_missing_ones() {
    let mut app = three();
    let _ = app.update(Message::SaveLayoutPreview);
    // Windows 11 and 22 close. Two new windows share window 22's title, and
    // nothing shares window 11's title.
    let _ = app.sync_window(11, None);
    let _ = app.sync_window(22, None);
    let template = app.windows[0].clone();
    app.windows.push(WindowInfo {
        hwnd: 44,
        title: "Fixture 22".into(),
        ..template.clone()
    });
    app.windows.push(WindowInfo {
        hwnd: 55,
        title: "Fixture 22".into(),
        ..template.clone()
    });
    let _ = app.update(Message::RestoreLayoutPreview);
    let (ambiguous_saved, candidates, missing_saved) = {
        let preview = app.batch_preview().expect("preview");
        assert_eq!(preview.windows.len(), 1, "33 still matches by handle");
        assert_eq!(preview.unresolved.len(), 2);
        let ambiguous = preview
            .unresolved
            .iter()
            .find(|item| !item.ambiguous.is_empty())
            .expect("ambiguous item");
        assert_eq!(ambiguous.ambiguous, [44, 55]);
        let missing = preview
            .unresolved
            .iter()
            .find(|item| item.ambiguous.is_empty())
            .expect("missing item");
        assert_eq!(missing.saved.hwnd, 11);
        (
            ambiguous.saved.hwnd,
            ambiguous.ambiguous.clone(),
            missing.saved.hwnd,
        )
    };
    // A missing item has no candidates, so it can never be resolved by handle.
    let _ = app.update(Message::ResolveRestoreMatch(missing_saved, 44));
    let matched = app.batch_preview().unwrap().windows.len();
    assert_eq!(matched, 1, "missing items cannot be resolved");
    // Only a listed candidate may be chosen for an ambiguous item.
    let _ = app.update(Message::ResolveRestoreMatch(ambiguous_saved, 33));
    let matched = app.batch_preview().unwrap().windows.len();
    assert_eq!(matched, 1, "an unlisted handle is rejected");
    let _ = app.update(Message::ResolveRestoreMatch(ambiguous_saved, candidates[1]));
    let preview = app.batch_preview().unwrap();
    assert_eq!(preview.windows.len(), 2);
    assert_eq!(preview.windows[1].target.hwnd, candidates[1]);
    assert!(preview.windows[1].rect == template.rect);
    let _ = app.update(Message::CancelBatch);
}

#[test]
fn batch_template_preview_keeps_every_skip_reason_and_disables_confirmation() {
    let mut app = three();
    for win in &mut app.windows[..2] {
        win.state = WindowState::Minimized;
    }
    select_two(&mut app);
    let _ = app.update(Message::BatchTemplatePreview(LayoutTemplate::LeftHalf));
    let preview = app.batch_preview().expect("all-skipped preview");
    assert!(preview.windows.is_empty());
    assert_eq!(preview.skipped.len(), 2);
    assert!(preview
        .skipped
        .iter()
        .all(|item| item.reason == crate::templates::TemplateSkipReason::Minimized));
    assert_eq!(app.status, app.tr("template_preview_empty"));
    let _ = app.update(Message::ConfirmBatch);
    assert!(app.batch_preview().is_some());
    assert!(app.last_move.is_none());
    assert!(app
        .windows
        .iter()
        .take(2)
        .all(|win| win.state == WindowState::Minimized));
}
#[test]
fn restore_with_no_matching_window_creates_no_preview() {
    let mut app = three();
    let _ = app.update(Message::SaveLayoutPreview);
    app.windows.clear();
    app.windows.push(WindowInfo {
        hwnd: 99,
        title: "Unrelated".into(),
        ..sample().windows[0].clone()
    });
    let _ = app.update(Message::RestoreLayoutPreview);
    assert!(app.batch_preview().is_none());
    assert_eq!(app.status, app.tr("layout_restore_unmatched"));
}

#[test]
fn any_selection_change_cancels_a_pending_preview() {
    let mut app = three();
    select_two(&mut app);
    let _ = app.update(Message::BatchMovePreview(1));
    assert!(app.batch_preview().is_some());
    let _ = app.update(Message::ListPress(33));
    assert!(app.batch_preview().is_none());
    assert_eq!(app.selected_handles(), [33]);
    let _ = app.update(Message::SaveLayoutPreview);
    let _ = app.update(Message::ListPress(11));
    assert!(
        app.multi_select.layout_snapshot.is_some(),
        "a saved layout outlives selection changes"
    );
}

#[test]
fn switching_screens_cancels_a_pending_preview_like_the_undo_record() {
    let mut app = three();
    select_two(&mut app);
    let _ = app.update(Message::BatchMovePreview(1));
    // The watcher reports a changed screen set. The branch refreshes through Win32,
    // so only the preview state is asserted here, not the enumerated screens.
    let changed = vec![Screen {
        monitor: 9,
        rect: Rect {
            left: 0,
            top: 0,
            right: 1280,
            bottom: 720,
        },
        primary: true,
        work_rect: None,
        dpi: 96,
    }];
    let _ = app.update(Message::DesktopScreensChanged(changed));
    assert!(
        app.batch_preview().is_none(),
        "a preview may not target a renumbered screen"
    );
}

#[test]
fn escape_cancels_a_pending_preview_before_clearing_the_search() {
    use shortcuts::Shortcut;
    let mut app = three();
    select_two(&mut app);
    app.query = "Fixture".into();
    let _ = app.update(Message::BatchMovePreview(1));
    assert_eq!(app.handle_shortcut(Shortcut::Escape, true).units(), 0);
    assert!(app.batch_preview().is_none());
    assert_eq!(
        app.query, "Fixture",
        "the first Escape only cancels the preview"
    );
    let _ = app.handle_shortcut(Shortcut::Escape, true);
    assert!(app.query.is_empty());
}

#[test]
fn batch_shortcuts_do_not_run_while_a_preview_is_pending() {
    use shortcuts::Shortcut;
    let mut app = three();
    select_two(&mut app);
    let _ = app.update(Message::BatchMovePreview(1));
    let before = app.windows.clone();
    let _ = app.handle_shortcut(Shortcut::MoveToCursor, true);
    assert_eq!(app.windows, before);
    assert!(app.batch_preview().is_some());
}

#[test]
fn every_new_batch_key_has_three_translations() {
    for key in [
        "batch_preview_ready",
        "batch_title",
        "batch_selected_count",
        "batch_preview_move",
        "batch_preview_template",
        "batch_preview_restore",
        "batch_preview_screen",
        "batch_preview_rect",
        "batch_preview_hint",
        "layout_restore_missing_item",
        "layout_restore_ambiguous_item",
        "batch_confirm",
        "batch_cancel",
        "batch_move_done",
        "batch_template_done",
        "layout_restore_done",
        "batch_cancelled",
        "batch_failed_item",
        "batch_item_invalid",
        "batch_item_failed",
        "batch_need_more",
        "batch_too_many",
        "batch_screen_invalid",
        "batch_window_unusable",
        "batch_save_layout",
        "batch_restore_layout",
        "layout_saved_preview",
        "layout_save_empty",
        "layout_restore_missing",
        "layout_restore_unmatched",
        "layout_restore_ambiguous",
    ] {
        for language in [
            crate::i18n::Language::ZhCn,
            crate::i18n::Language::ZhTw,
            crate::i18n::Language::En,
        ] {
            assert!(
                !crate::i18n::tr(language, key).is_empty(),
                "{key} missing {language:?}"
            );
        }
        assert_ne!(
            crate::i18n::tr(crate::i18n::Language::ZhCn, key),
            crate::i18n::tr(crate::i18n::Language::En, key),
            "{key}"
        );
        assert_ne!(
            crate::i18n::tr(crate::i18n::Language::ZhTw, key),
            crate::i18n::tr(crate::i18n::Language::En, key),
            "{key}"
        );
    }
}
