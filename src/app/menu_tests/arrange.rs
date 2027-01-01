use super::*;
use crate::app::arrange::Choice;
use crate::model::{Rect, WindowState};
use crate::templates::{ArrangeMode, ArrangeSkipReason, LayoutTemplate};

fn sample() -> App {
    let mut app = super::sample();
    for win in &mut app.windows {
        win.rect.right = 260;
        win.rect.bottom = 140;
    }
    app
}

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
fn arrange_keyboard_previews_right_click_scope_and_rejects_stale_actions() {
    use iced::keyboard::key::Named;
    for (mode, template) in [
        (ArrangeMode::CurrentScreen, LayoutTemplate::TileHorizontal),
        (ArrangeMode::Selected, LayoutTemplate::TileVertical),
    ] {
        let mut app = sample();
        let rect = app.windows[0].rect;
        add_window(&mut app, 33, 0, rect);
        if mode == ArrangeMode::Selected {
            select_all(&mut app, &[11, 22]);
        }
        let before = app.windows.clone();
        press_row(&mut app, 0, Button::Right);
        let menu = app.menu.state.menu();
        let label = if mode == ArrangeMode::Selected {
            "排列已选窗口"
        } else {
            "排列当前屏幕"
        };
        assert_eq!(menu.item(MenuItem::ArrangeMenu).unwrap().label, label);
        for item in menu::ARRANGE_TEMPLATES {
            assert_eq!(
                menu.item(MenuItem::Arrange(item)).unwrap().label,
                app.tr(item.label_key())
            );
        }
        let stale = Message::Menu(
            app.menu.generation,
            context_menu::Event::Menu(dropdown_menu::Event::Activate(MenuItem::Arrange(template))),
        );
        key(&mut app, Named::End);
        key(&mut app, Named::ArrowUp);
        key(&mut app, Named::ArrowUp);
        assert_eq!(
            app.menu.state.menu().highlighted(),
            Some(MenuItem::ArrangeMenu)
        );
        key(&mut app, Named::ArrowRight);
        key(&mut app, Named::End);
        if template == LayoutTemplate::TileHorizontal {
            key(&mut app, Named::ArrowUp);
        }
        let tree = app.accessibility_tree();
        let id = format!("window-move:menu:{}", template.label_key());
        assert!(tree.nodes[tree.find(&id).unwrap()].focused);
        key(&mut app, Named::Enter);
        assert!(!app.menu.state.is_open());
        let plan = app.arrange_preview.as_ref().unwrap();
        assert_eq!((plan.mode, plan.template), (mode, template));
        assert_eq!(
            plan.participants.len(),
            if mode == ArrangeMode::Selected { 2 } else { 3 }
        );
        assert_eq!(app.windows, before);
        let _ = app.handle_shortcut(shortcuts::Shortcut::Escape, true);
        let _ = app.update(stale);
        assert!(app.arrange_preview.is_none());
    }
}

#[test]
fn arrange_preview_rejects_a_replaced_monitor_with_identical_bounds() {
    let mut app = sample();
    app.select_window(11, false);
    let _ = app.update(Message::ArrangeCurrentPreview(LayoutTemplate::TileVertical));
    assert!(app.arrange_preview.is_some());
    app.screens[0].monitor = 55;
    let _ = app.update(Message::ConfirmArrange);
    assert_eq!(app.status, app.tr("arrange_preview_changed"));
    assert!(app.last_move.is_none());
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
        .all(|rect| (960..1920).contains(&rect.left)));

    let _ = app.update(Message::ArrangeScreen(0));
    let preview = app.arrange_preview.as_ref().expect("preview");
    assert_eq!(preview.screen, 0);
    assert_eq!(preview.participants.len(), 3);
    assert!(preview
        .rects
        .iter()
        .all(|rect| (0..960).contains(&rect.left)));
}

#[test]
fn arrange_preview_keeps_every_participant_when_space_is_limited() {
    let mut app = sample();
    let rect = app.windows[0].rect;
    for hwnd in [33, 44, 55, 66] {
        add_window(&mut app, hwnd, 0, rect);
    }
    let _ = app.update(Message::ListPress(11));
    let _ = app.update(Message::ArrangeCurrentPreview(LayoutTemplate::Stack));
    let preview = app.arrange_preview.as_ref().expect("preview");
    assert_eq!(preview.participants.len(), 6);
    assert!(preview.skipped.is_empty());
}

#[test]
fn arrange_cascade_preview_allows_windows_larger_than_the_work_area() {
    let mut app = sample();
    let rect = Rect {
        left: 0,
        top: 0,
        right: 960,
        bottom: 640,
    };
    for win in &mut app.windows {
        win.rect = rect;
    }
    let _ = app.update(Message::ListPress(11));
    let _ = app.update(Message::ArrangeCurrentPreview(LayoutTemplate::Cascade));
    let preview = app.arrange_preview.as_ref().expect("preview");
    let area = crate::templates::work_area(&app.screens[0]);
    assert_eq!(preview.blocked, None);
    assert_eq!(preview.rects.len(), 2);
    for rect in &preview.rects {
        assert!(area.contains(rect.left, rect.top), "{rect:?}");
        assert_eq!((rect.width(), rect.height()), (960, 640));
    }
    assert!(preview
        .rects
        .iter()
        .any(|rect| rect.right > area.right || rect.bottom > area.bottom));
    let tree = app.accessibility_tree();
    assert!(tree.nodes[tree.find("window-move:arrange:confirm").unwrap()].enabled);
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
#[ignore = "requires a private Windows desktop with disposable fixtures"]
fn desktop_arrange_mixed_styles_confirm_and_undo_all_five_modes() {
    #[link(name = "user32")]
    extern "system" {
        fn SetWindowLongW(hwnd: usize, index: i32, value: i32) -> i32;
    }
    let (mut app, handles) = desktop_list::<3>();
    let fixed = handles[1];
    let original = handles.map(|hwnd| win32::window_placement(hwnd).unwrap());
    select_all(&mut app, &handles);
    let _ = app.update(Message::ArrangeSelectedPreview(
        LayoutTemplate::TileHorizontal,
    ));
    assert!(win32::is_resizable(fixed));
    // Drop WS_THICKFRAME after preview to exercise the live style check.
    assert_ne!(unsafe { SetWindowLongW(fixed, -16, 0x10cb0000) }, 0);
    assert!(!win32::is_resizable(fixed));
    let _ = app.update(Message::ConfirmArrange);
    assert_eq!(app.status, app.tr("arrange_preview_changed"));
    assert!(app.last_move.is_none());
    for template in menu::ARRANGE_TEMPLATES {
        select_all(&mut app, &handles);
        let _ = app.update(Message::ArrangeSelectedPreview(template));
        let preview = app.arrange_preview.clone().unwrap();
        let _ = app.update(Message::ConfirmArrange);
        assert_eq!(app.status, app.tr("arrange_done").replace("{count}", "3"));
        let moved = handles.map(|hwnd| win32::window_placement(hwnd).unwrap());
        for (win, expected) in preview.participants.iter().zip(&preview.rects) {
            assert_eq!(win32::window_placement(win.hwnd).unwrap().rect, *expected);
        }
        for (index, win) in moved.iter().enumerate() {
            let before = original[index].rect;
            if index == 1 || template == LayoutTemplate::Cascade {
                assert_eq!(
                    (win.rect.width(), win.rect.height()),
                    (before.width(), before.height())
                );
            } else {
                assert_eq!(win.rect.width(), moved[0].rect.width());
                assert_eq!(win.rect.height(), moved[0].rect.height());
            }
        }
        let _ = app.handle_shortcut(shortcuts::Shortcut::UndoMove, true);
        assert_eq!(
            handles.map(|hwnd| win32::window_placement(hwnd).unwrap()),
            original
        );
    }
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

#[test]
fn arrange_cascade_uses_layout_z_order_in_both_scopes_and_rejects_reordering() {
    for selected in [false, true] {
        let mut app = sample();
        let rect = Rect {
            left: 10,
            top: 10,
            right: 330,
            bottom: 200,
        };
        app.windows.iter_mut().for_each(|win| win.rect = rect);
        add_window(&mut app, 33, 0, rect);
        app.z_order = [1, 2, 0].map(|i| app.windows[i].target()).to_vec();
        if selected {
            select_all(&mut app, &[11, 22, 33]);
            app.preview_arrange_selected(LayoutTemplate::Cascade);
        } else {
            app.select_window(11, false);
            app.preview_arrange_current(LayoutTemplate::Cascade);
        }
        let preview = app.arrange_preview.as_ref().unwrap();
        assert_eq!(
            preview
                .participants
                .iter()
                .map(WindowInfo::target)
                .collect::<Vec<_>>(),
            app.z_order
        );
        assert!(preview
            .rects
            .windows(2)
            .all(|p| p[0].left > p[1].left && p[0].top > p[1].top));
        app.z_order.swap(0, 1);
        let _ = app.update(Message::ConfirmArrange);
        assert_eq!(app.status, app.tr("arrange_preview_changed"));
        assert!(app.last_move.is_none());
    }
}

#[test]
#[ignore = "requires a private Windows desktop with disposable fixtures"]
fn desktop_arrange_cascade_detects_real_z_change_before_watcher() {
    let (mut app, handles) = desktop_list::<3>();
    select_all(&mut app, &handles);
    let before = handles.map(win32::window_placement);
    app.preview_arrange_selected(LayoutTemplate::Cascade);
    let front = app.arrange_preview.as_ref().unwrap().participants[0].hwnd;
    send_to_back(front);
    let _ = app.update(Message::ConfirmArrange);
    assert_eq!(app.status, app.tr("arrange_preview_changed"));
    assert_eq!(handles.map(win32::window_placement), before);
    assert!(app.last_move.is_none());
    for hwnd in handles {
        destroy_fixture(hwnd);
    }
}

fn send_to_back(hwnd: usize) {
    #[link(name = "user32")]
    extern "system" {
        fn SetWindowPos(
            hwnd: usize,
            after: usize,
            x: i32,
            y: i32,
            w: i32,
            h: i32,
            flags: u32,
        ) -> i32;
    }
    const HWND_BOTTOM: usize = 1;
    const KEEP_RECT_AND_FOCUS: u32 = 0x13;
    assert_ne!(
        unsafe { SetWindowPos(hwnd, HWND_BOTTOM, 0, 0, 0, 0, KEEP_RECT_AND_FOCUS) },
        0
    );
}

#[test]
#[ignore = "requires a private Windows desktop with disposable fixtures"]
fn desktop_arrange_both_checkboxes_restore_and_undo_including_minimized_from_maximized() {
    let _profile = IsolatedSettings::new();
    let (mut app, handles) = desktop_list::<4>();
    let [normal, zoom, mini, both] = handles;
    for hwnd in [zoom, both] {
        win32::apply_window_action(hwnd, WindowAction::Maximize).unwrap();
    }
    for hwnd in [mini, both] {
        win32::apply_window_action(hwnd, WindowAction::Minimize).unwrap();
    }
    let positions = || handles.map(|hwnd| win32::window_placement(hwnd).unwrap());
    let before = positions();
    for hwnd in handles {
        let _ = app.sync_window(hwnd, win32::window_placement(hwnd));
    }
    app.select_window(normal, false);
    for template in [LayoutTemplate::Tile, LayoutTemplate::Cascade] {
        app.preview_arrange_current(template);
        if template == LayoutTemplate::Tile {
            let preview = app.arrange_preview.as_ref().unwrap();
            assert_eq!(preview.participants.len(), 1);
            assert_eq!(preview.skipped.len(), 3);
            assert!(preview.blocked.is_some());
            let _ = app.update(Message::ArrangeToggle(Choice::Minimized));
            let preview = app.arrange_preview.as_ref().unwrap();
            assert_eq!(preview.participants.len(), 3);
            assert_eq!(preview.skipped[0].reason, ArrangeSkipReason::Maximized);
            let _ = app.update(Message::ArrangeToggle(Choice::Maximized));
        }
        let preview = app.arrange_preview.clone().unwrap();
        assert_eq!(preview.participants.len(), 4);
        assert!(preview.skipped.is_empty());
        assert_eq!(positions(), before);
        let order = win32::window_z_order(&app.windows).unwrap();
        let _ = app.update(Message::ConfirmArrange);
        assert_eq!(app.status, app.tr("arrange_done").replace("{count}", "4"));
        for (win, expected) in preview.participants.iter().zip(preview.rects) {
            let actual = win32::window_placement(win.hwnd).unwrap();
            assert_eq!(actual.state, WindowState::Normal);
            assert_eq!(actual.rect, expected);
        }
        if template == LayoutTemplate::Cascade {
            assert_eq!(win32::window_z_order(&app.windows).unwrap(), order);
        }
        let _ = app.update(Message::UndoMove);
        assert_eq!(positions(), before);
    }
    win32::apply_window_action(both, WindowAction::Restore).unwrap();
    assert_eq!(
        win32::window_placement(both).unwrap().state,
        WindowState::Maximized
    );
    for hwnd in handles {
        destroy_fixture(hwnd);
    }
}

#[test]
#[ignore = "requires a private Windows desktop with disposable fixtures"]
fn desktop_arrange_cascade_preserves_z_and_undo_restores_maximized_placement() {
    let _profile = IsolatedSettings::new();
    let (mut app, handles) = desktop_list::<3>();
    let zoom = handles[0];
    let original = win32::window_placement(zoom).unwrap();
    win32::apply_window_action(zoom, WindowAction::Maximize).unwrap();
    send_to_back(zoom);
    let before = handles.map(|hwnd| win32::window_placement(hwnd).unwrap());
    let _ = app.sync_window(zoom, Some(before[0]));
    let order = win32::window_z_order(&app.windows).unwrap();
    select_all(&mut app, &handles);
    app.preview_arrange_selected(LayoutTemplate::Cascade);
    assert_eq!(app.arrange_preview.as_ref().unwrap().participants.len(), 2);
    let tree = app.accessibility_tree();
    assert!(tree.find("window-move:arrange:maximized").is_some());
    let _ = app.update(Message::ArrangeToggle(Choice::Maximized));
    let preview = app.arrange_preview.as_ref().unwrap();
    assert_eq!(preview.participants.len(), 3);
    assert_eq!(
        handles.map(|hwnd| win32::window_placement(hwnd).unwrap()),
        before
    );
    let _ = app.update(Message::ConfirmArrange);
    assert_eq!(app.status, app.tr("arrange_done").replace("{count}", "3"));
    assert_eq!(win32::window_z_order(&app.windows).unwrap(), order);
    let moved: Vec<_> = order
        .iter()
        .map(|target| win32::window_placement(target.hwnd).unwrap())
        .collect();
    assert!(moved
        .windows(2)
        .all(|p| p[0].rect.top > p[1].rect.top && p[0].rect.left > p[1].rect.left));
    for placement in moved {
        assert_eq!(placement.state, WindowState::Normal);
        assert_eq!(placement.rect.width(), original.rect.width());
        assert_eq!(placement.rect.height(), original.rect.height());
    }
    let _ = app.update(Message::UndoMove);
    assert_eq!(
        handles.map(|hwnd| win32::window_placement(hwnd).unwrap()),
        before
    );
    assert_eq!(win32::window_z_order(&app.windows).unwrap(), order);
    win32::apply_window_action(zoom, WindowAction::Restore).unwrap();
    assert_eq!(win32::window_placement(zoom).unwrap(), original);
    for hwnd in handles {
        destroy_fixture(hwnd);
    }
}

#[test]
#[ignore = "requires a private Windows desktop with disposable fixtures"]
fn desktop_arrange_cascade_keeps_oversized_resizable_and_fixed_windows() {
    let _profile = IsolatedSettings::new();
    #[link(name = "user32")]
    extern "system" {
        fn SetWindowPos(
            hwnd: usize,
            after: usize,
            x: i32,
            y: i32,
            cx: i32,
            cy: i32,
            flags: u32,
        ) -> i32;
        fn SetWindowLongW(hwnd: usize, index: i32, value: i32) -> i32;
    }
    const SWP_NOZORDER: u32 = 0x0004;
    const SWP_NOACTIVATE: u32 = 0x0010;
    let (mut app, [resizable, fixed]) = desktop_list::<2>();
    let screen = app
        .screens
        .iter()
        .find(|screen| screen.primary)
        .unwrap()
        .clone();
    let area = crate::templates::work_area(&screen);
    let width = area.width() + 60;
    let height = area.height() + 60;
    assert_ne!(unsafe { SetWindowLongW(fixed, -16, 0x10cb0000) }, 0);
    assert!(!win32::is_resizable(fixed));
    assert!(win32::is_resizable(resizable));
    assert_ne!(
        unsafe { SetWindowPos(fixed, 1, 220, 120, width, height, SWP_NOACTIVATE) },
        0
    );
    assert_ne!(
        unsafe {
            SetWindowPos(
                resizable,
                0,
                300,
                160,
                width,
                height,
                SWP_NOZORDER | SWP_NOACTIVATE,
            )
        },
        0
    );
    let fresh = || {
        let screens = enumerate_screens().unwrap();
        let mut windows = enumerate_windows(0, &screens);
        windows.retain(|win| win.hwnd == resizable || win.hwnd == fixed);
        windows.sort_by_key(|win| if win.hwnd == resizable { 0 } else { 1 });
        windows
    };
    let before = fresh();
    assert_eq!(before.len(), 2);
    let sizes: Vec<_> = before
        .iter()
        .map(|win| (win.rect.width(), win.rect.height()))
        .collect();
    for (window_width, window_height) in &sizes {
        assert!(*window_width > area.width() && *window_height > area.height());
    }
    app.windows = before.clone();
    app.sync_z_order();
    select_all(&mut app, &[resizable, fixed]);
    app.preview_arrange_selected(LayoutTemplate::Cascade);
    let preview = app.arrange_preview.clone().expect("preview");
    assert_eq!(preview.blocked, None);
    assert_eq!(preview.participants.len(), 2);
    assert_eq!(preview.participants[0].hwnd, resizable);
    assert_eq!(preview.participants[1].hwnd, fixed);
    for ((win, planned), size) in preview.participants.iter().zip(&preview.rects).zip(&sizes) {
        assert_eq!(
            (planned.width(), planned.height()),
            *size,
            "hwnd {}",
            win.hwnd
        );
        assert!(area.contains(planned.left, planned.top));
        assert!(planned.right > area.right && planned.bottom > area.bottom);
    }
    let order = win32::window_z_order(&app.windows).unwrap();
    let _ = app.update(Message::ConfirmArrange);
    assert_eq!(app.status, app.tr("arrange_done").replace("{count}", "2"));
    for ((win, planned), size) in preview.participants.iter().zip(&preview.rects).zip(&sizes) {
        let actual = win32::window_placement(win.hwnd).unwrap();
        assert_eq!(actual.state, WindowState::Normal);
        assert_eq!(actual.rect, *planned);
        assert_eq!((actual.rect.width(), actual.rect.height()), *size);
        assert!(area.contains(actual.rect.left, actual.rect.top));
        assert!(actual.rect.right > area.right && actual.rect.bottom > area.bottom);
    }
    assert_eq!(win32::window_z_order(&app.windows).unwrap(), order);
    let _ = app.update(Message::UndoMove);
    assert_eq!(fresh(), before);
    destroy_fixture(resizable);
    destroy_fixture(fixed);
}

/// `SendMessageTimeoutW` returns the message's `LRESULT`, and `DefWindowProc`
/// answers `WM_GETMINMAXINFO` with zero. Treating that as "no size available"
/// degrades ordinary resizable windows to a fixed size whose `min` overflows
/// the grid tracks, so the four grid arrangements wrongly become unconfirmable.
/// A real Notepad window returns that zero, so it drives the reproduction here.
#[test]
#[ignore = "requires a private Windows desktop with disposable fixtures"]
fn desktop_arrange_grid_modes_confirm_for_ordinary_resizable_windows() {
    #[link(name = "user32")]
    extern "system" {
        fn SetWindowPos(
            hwnd: usize,
            after: usize,
            x: i32,
            y: i32,
            cx: i32,
            cy: i32,
            flags: u32,
        ) -> i32;
    }
    let _profile = IsolatedSettings::new();
    const SWP_NOZORDER: u32 = 0x0004;
    const SWP_NOACTIVATE: u32 = 0x0010;
    let (mut app, [first, second, third]) = desktop_list::<3>();
    let screen = app
        .screens
        .iter()
        .find(|screen| screen.primary)
        .unwrap()
        .clone();
    let area = crate::templates::work_area(&screen);
    let dir = std::env::temp_dir().join(format!("wm-grid-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let document = dir.join("grid.txt");
    std::fs::write(&document, "grid fixture\n").unwrap();
    let mut child = std::process::Command::new(r"C:\Windows\System32\notepad.exe")
        .arg(&document)
        .spawn()
        .expect("spawn notepad");
    let mut notepad = 0;
    for _ in 0..150 {
        let found = win32::enumerate_windows(0, &app.screens)
            .into_iter()
            .find(|win| win.program.eq_ignore_ascii_case("notepad.exe"));
        if let Some(win) = found {
            notepad = win.hwnd;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    assert_ne!(
        notepad, 0,
        "expected a real Notepad window on the private desktop"
    );
    let handles: Vec<usize> = [notepad, first, second, third].into_iter().collect();
    for (index, hwnd) in handles.iter().enumerate() {
        assert!(win32::is_resizable(*hwnd));
        assert_ne!(
            unsafe {
                SetWindowPos(
                    *hwnd,
                    0,
                    20 + index as i32 * 40,
                    20,
                    900,
                    600,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                )
            },
            0
        );
    }
    let fresh = || {
        let screens = enumerate_screens().unwrap();
        let mut listed = win32::enumerate_windows(0, &screens);
        listed.retain(|win| handles.contains(&win.hwnd));
        listed.sort_by_key(|win| handles.iter().position(|hwnd| *hwnd == win.hwnd));
        listed
    };
    let before = fresh();
    assert_eq!(before.len(), 4);
    for win in &before {
        let reported = win32::arrange_size(win, &screen).expect("tracking size");
        assert!(
            reported.resizable,
            "real Notepad must stay adjustable, got {reported:?}"
        );
        assert_ne!(
            reported.min,
            (reported.normal.width(), reported.normal.height())
        );
        assert_ne!(
            (reported.min.0, reported.min.1),
            (area.width(), area.height())
        );
    }
    app.windows = before.clone();
    app.sync_z_order();
    select_all(&mut app, &handles);
    // Cascade keeps its move-only rule and never reads the tracking `min`.
    app.preview_arrange_selected(LayoutTemplate::Cascade);
    let cascade = app.arrange_preview.clone().expect("cascade preview");
    assert_eq!(cascade.blocked, None);
    assert_eq!(cascade.participants.len(), handles.len());
    for (win, rect) in cascade.participants.iter().zip(&cascade.rects) {
        assert_eq!(
            (rect.width(), rect.height()),
            (
                win32::window_placement(win.hwnd).unwrap().rect.width(),
                win32::window_placement(win.hwnd).unwrap().rect.height()
            )
        );
        assert!(area.contains(rect.left, rect.top));
    }
    select_all(&mut app, &handles);
    for template in [
        LayoutTemplate::Tile,
        LayoutTemplate::TileHorizontal,
        LayoutTemplate::TileVertical,
    ] {
        app.preview_arrange_selected(template);
        let preview = app.arrange_preview.clone().expect("preview");
        assert_eq!(
            preview.blocked, None,
            "{template:?} must stay executable for ordinary windows"
        );
        assert_eq!(preview.participants.len(), handles.len());
        let tree = app.accessibility_tree();
        assert!(
            tree.nodes[tree.find("window-move:arrange:confirm").unwrap()].enabled,
            "{template:?} confirm must stay enabled"
        );
    }
    app.windows = fresh();
    app.sync_z_order();
    select_all(&mut app, &handles);
    app.preview_arrange_selected(LayoutTemplate::Stack);
    let stack = app.arrange_preview.clone().expect("stack preview");
    assert_eq!(stack.blocked, None, "Stack must stay executable");
    let tree = app.accessibility_tree();
    assert!(tree.nodes[tree.find("window-move:arrange:confirm").unwrap()].enabled);
    let _ = app.update(Message::ConfirmArrange);
    let done = app.tr("arrange_done").replace("{count}", "4");
    let changed = app.tr("arrange_preview_changed");
    assert!(
        app.status == done || app.status == changed,
        "Stack confirm ended with unexpected status: {:?}",
        app.status
    );
    let _ = child.kill();
    let _ = child.wait();
    std::fs::remove_dir_all(&dir).ok();
    for hwnd in [first, second, third] {
        destroy_fixture(hwnd);
    }
}
