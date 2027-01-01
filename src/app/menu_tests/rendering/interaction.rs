use super::compact_icons::container_bounds;
use super::*;

pub(in crate::app::menu_tests) fn send(
    app: &mut App,
    cache: &mut Cache,
    point: Point,
    events: &[iced::Event],
) -> Vec<Message> {
    let mut renderer = iced::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.));
    let mut ui = UserInterface::build(
        app.view(),
        Size::new(1080., 760.),
        std::mem::take(cache),
        &mut renderer,
    );
    let mut messages = Vec::new();
    let _ = ui.update(
        events,
        mouse::Cursor::Available(point),
        &mut renderer,
        &mut clipboard::Null,
        &mut messages,
    );
    *cache = ui.into_cache();
    for msg in &messages {
        let _ = app.update(msg.clone());
    }
    messages
}

fn click(app: &mut App, cache: &mut Cache, x: f32, y: f32) -> Vec<Message> {
    let point = Point::new(x, y);
    send(
        app,
        cache,
        point,
        &[
            iced::Event::Mouse(mouse::Event::CursorMoved { position: point }),
            iced::Event::Mouse(ButtonPressed(Button::Left)),
            iced::Event::Mouse(mouse::Event::ButtonReleased(Button::Left)),
        ],
    )
}

#[test]
fn compact_rows_keep_row_height_and_click_targets() {
    use iced::advanced::widget::{operation::Outcome, Id, Operation};

    struct RowBounds {
        target: Id,
        value: Option<iced::Rectangle>,
    }
    impl<T: Send + 'static> Operation<T> for RowBounds {
        fn traverse(&mut self, visit: &mut dyn FnMut(&mut dyn Operation<T>)) {
            visit(self);
        }

        fn container(&mut self, id: Option<&Id>, bounds: iced::Rectangle) {
            if id == Some(&self.target) {
                self.value = Some(bounds);
            }
        }

        fn finish(&self) -> Outcome<T> {
            Outcome::None
        }
    }

    let mut app = scenario();
    app.windows.truncate(1);
    app.selected = None;
    let mut heights = Vec::new();
    for mode in [
        ThumbnailMode::Large,
        ThumbnailMode::Small,
        ThumbnailMode::Compact,
    ] {
        app.thumb = mode;
        let bounds = {
            let mut renderer = iced::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.));
            let mut ui: UserInterface<Message, iced::Theme, iced::Renderer> = UserInterface::build(
                app.view(),
                Size::new(1080., 760.),
                Cache::default(),
                &mut renderer,
            );
            let mut bounds = RowBounds {
                target: shortcuts::row_id(11),
                value: None,
            };
            ui.operate(&renderer, &mut bounds);
            bounds
                .value
                .unwrap_or_else(|| panic!("{mode:?}: missing row"))
        };
        heights.push(bounds.height);
        if mode == ThumbnailMode::Compact {
            let mut cache = Cache::default();
            click(
                &mut app,
                &mut cache,
                bounds.x + bounds.width / 2.0,
                bounds.y + bounds.height / 2.0,
            );
            assert_eq!(app.selected, Some(11));
        }
    }
    assert_eq!(heights, [84.0, 70.0, 70.0]);
}

#[test]
#[ignore = "requires a private Windows desktop with disposable fixtures"]
fn desktop_find_select_move_template_undo_and_pin() {
    let (mut app, [other, hwnd]) = desktop_list();
    let before = win32::window_placement(hwnd).unwrap();
    let untouched = win32::window_placement(other).unwrap();
    let mut cache = Cache::default();
    let size = Size::new(1080., 760.);
    let search = Point::new(315., 25.);
    click(&mut app, &mut cache, search.x, search.y);
    let input = iced::Event::InputMethod(iced::advanced::input_method::Event::Commit(
        "MenuFixture1".into(),
    ));
    let query = send(&mut app, &mut cache, search, &[input]);
    assert_eq!(app.query, "MenuFixture1", "{query:?}");
    let selected = click(&mut app, &mut cache, 100., 115.);
    assert_eq!(app.selected, Some(hwnd), "{selected:?}");
    assert!(app.drag.is_none());
    draw(&app, size, 1., "found");
    let moved = click(&mut app, &mut cache, 929., 166.);
    let after = win32::window_placement(hwnd).unwrap();
    assert_ne!(after, before, "{moved:?} {}", app.status);
    draw(&app, size, 1., "moved");
    let undone = click(&mut app, &mut cache, 1000., 736.);
    assert_eq!(win32::window_placement(hwnd), Some(before), "{undone:?}");
    let menu_point = Point::new(100., 115.);
    send(
        &mut app,
        &mut cache,
        menu_point,
        &[iced::Event::Mouse(ButtonPressed(Button::Right))],
    );
    assert!(app
        .menu
        .state
        .is_open_on(&app.selected_window().unwrap().target()));
    use super::super::batch::named;
    use iced::keyboard::key::Named;
    for key in [
        Named::End,
        Named::ArrowUp,
        Named::ArrowUp,
        Named::ArrowUp,
        Named::ArrowRight,
    ] {
        send(&mut app, &mut cache, menu_point, &[named(key)]);
    }
    draw(&app, size, 1., "choose");
    let applied = send(&mut app, &mut cache, menu_point, &[named(Named::Enter)]);
    let placed = win32::window_placement(hwnd).unwrap();
    let screen = app
        .screens
        .iter()
        .find(|s| s.monitor == before.monitor)
        .unwrap();
    assert_eq!(
        placed.rect,
        crate::templates::plan_single(
            LayoutTemplate::LeftHalf,
            screen,
            crate::templates::ArrangeSize::flexible(before.rect)
        )
        .unwrap(),
        "{applied:?} {}",
        app.status
    );
    assert_eq!(placed.monitor, before.monitor);
    draw(&app, size, 1., "applied");
    click(&mut app, &mut cache, 1000., 736.);
    assert_eq!(win32::window_placement(hwnd), Some(before));
    draw(&app, size, 1., "undo");
    let target = app.selected_window().unwrap().target();
    for pinned in [true, false] {
        let _ = app.update(Message::Run(
            target,
            Command::Action(WindowAction::ToggleTopmost),
        ));
        assert_eq!(win32::window_placement(hwnd).unwrap().topmost, pinned);
        assert_eq!(app.selected_window().unwrap().topmost, pinned);
    }
    assert_eq!(win32::window_placement(other), Some(untouched));
    println!("Fixture search and click: {before:?} -> {after:?} -> undo -> {placed:?} -> undo; pin on/off");
    destroy_fixture(hwnd);
    destroy_fixture(other);
}

#[test]
#[ignore = "requires a private Windows desktop with a disposable fixture"]
fn desktop_preview_two_views_during_automatic_refresh() {
    use iced::futures::executor::block_on_stream;
    use iced_runtime::{task, Action};
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{SetWindowPos, SWP_NOACTIVATE, SWP_NOZORDER};

    let (mut app, [hwnd]) = desktop_list();
    let mut previous = None;
    let size = Size::new(1080., 760.);
    app.layout_viewport = size;
    for (width, height) in [(740, 540), (550, 630)] {
        unsafe {
            SetWindowPos(
                HWND(hwnd as _),
                None,
                90,
                90,
                width,
                height,
                SWP_NOACTIVATE | SWP_NOZORDER,
            )
            .unwrap();
        }
        app.view
            .group
            .update(toggle_group::Event::Toggle(ViewMode::List));
        let pending = app.update(Message::DesktopWindowListChanged);
        app.windows.retain(|win| win.pid == std::process::id());
        app.previews.retain_windows(&app.windows);
        assert_eq!(app.windows.len(), 1);
        assert_eq!(app.windows[0].hwnd, hwnd);
        assert_eq!(app.windows[0].pid, std::process::id());
        let stream = task::into_stream(pending).unwrap();
        for event in block_on_stream(stream) {
            if let Action::Output(message) = event {
                let _ = app.update(message);
            }
        }
        app.windows.retain(|win| win.pid == std::process::id());
        app.previews.retain_windows(&app.windows);
        assert_eq!(app.previews.frames.len(), 1);
        assert!(app.previews.frames[&hwnd].captured);
        let frame = &app.previews.frames[&hwnd];
        assert_eq!(frame.layout, frame.list);
        let iced::widget::image::Handle::Rgba {
            width: w,
            height: h,
            ..
        } = &frame.layout
        else {
            panic!("expected an RGBA thumbnail");
        };
        assert_ne!(previous, Some((*w, *h)));
        assert_eq!(*w, crate::model::LIST_PREVIEW_WIDTH as u32);
        previous = Some((*w, *h));
        println!(
            "outer={width}x{height}, preview={w}x{h}, generation={}",
            app.previews.generation
        );
        for mode in [ViewMode::List, ViewMode::Layout] {
            app.view.group.update(toggle_group::Event::Toggle(mode));
            draw(&app, size, 1., &format!("frame-{width}-{mode:?}"));
        }
    }
    // Deliver only the last of a burst of refreshes. Obsolete tasks should
    // expire before PrintWindow and cannot repopulate a removed window.
    win32::PRINTS.set(0);
    let queued: Vec<_> = (0..12)
        .map(|_| {
            let work = app.update(Message::Refresh);
            app.windows.retain(|win| win.pid == std::process::id());
            app.previews.retain_windows(&app.windows);
            work
        })
        .collect();
    for task in queued.into_iter().rev() {
        for event in block_on_stream(task::into_stream(task).unwrap()) {
            if let Action::Output(message) = event {
                let _ = app.update(message);
            }
        }
    }
    app.windows.retain(|win| win.pid == std::process::id());
    app.previews.retain_windows(&app.windows);
    assert_eq!(win32::PRINTS.get(), 1);
    assert_eq!(app.previews.frames.len(), 1);
    destroy_fixture(hwnd);
    let _ = app.update(Message::DesktopWindowListChanged);
    app.windows.retain(|win| win.pid == std::process::id());
    app.previews.retain_windows(&app.windows);
    assert!(app.previews.frames.is_empty());
    assert!(app.previews.requests.is_empty());
}

#[test]
fn straddling_window_has_one_list_row_and_one_hittable_card_at_mixed_dpi() {
    use crate::layout::{hit_test, layout_card_rect, layout_draw_order};
    let mut app = scenario();
    app.windows.truncate(1);
    app.windows[0].rect = Rect {
        left: -220,
        top: 90,
        right: 260,
        bottom: 490,
    };
    app.layout_viewport = Size::new(1500., 820.);
    for (monitor, scale) in [(0, 1.), (1, 1.5)] {
        app.windows[0].screen = monitor;
        app.display_scale = scale;
        let groups = app.window_groups();
        assert_eq!(groups[0].0, monitor);
        assert_eq!(
            groups.iter().map(|(_, items)| items.len()).sum::<usize>(),
            1
        );
        let order = layout_draw_order(&app.windows, &app.z_order);
        assert_eq!(order.len(), 1);
        let geometry = app.layout_geo().0;
        let card = layout_card_rect(order[0], &geometry);
        for x in [card.left + 1, card.right - 1] {
            let y = card.top + card.height() / 2;
            assert_eq!(
                hit_test(&geometry, order.iter().copied(), x as f32, y as f32),
                Some(11)
            );
        }
        app.view
            .group
            .update(toggle_group::Event::Toggle(ViewMode::Layout));
        let _ = app.capture_previews();
        assert_eq!(app.previews.requests.len(), 1);
        assert_eq!(
            app.previews.requests[&11].generation,
            app.previews.generation
        );
    }
}

#[test]
#[ignore = "requires a private Windows desktop with disposable fixtures"]
fn desktop_pin_on_captured_previews() {
    use iced::futures::executor::block_on_stream;
    use iced_runtime::{task, Action};
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        SetWindowLongPtrW, GWL_STYLE, WS_BORDER, WS_POPUP, WS_VISIBLE,
    };

    let (mut app, [hwnd]) = desktop_list();
    let target = app.windows[0].target();
    app.selected = Some(hwnd);
    let size = Size::new(980., 560.);
    app.layout_viewport = size;
    for dark in [false, true] {
        if dark {
            // Paint this test-owned STATIC as SS_BLACKRECT with a thin border.
            const SS_BLACKRECT: u32 = 4;
            let style = WS_POPUP.0 | WS_VISIBLE.0 | WS_BORDER.0 | SS_BLACKRECT;
            unsafe { SetWindowLongPtrW(HWND(hwnd as _), GWL_STYLE, style as isize) };
        }
        app.system_dark = dark;
        let stream = task::into_stream(app.request_previews(Some(hwnd))).unwrap();
        for event in block_on_stream(stream) {
            if let Action::Output(message) = event {
                let _ = app.update(message);
            }
        }
        assert!(app.previews.frames[&hwnd].captured);
        for pinned in [true, false] {
            let _ = app.update(Message::Run(
                target,
                Command::Action(WindowAction::ToggleTopmost),
            ));
            assert_eq!(win32::window_placement(hwnd).unwrap().topmost, pinned);
            assert_eq!(app.selected_window().unwrap().topmost, pinned);
            for mode in [ViewMode::List, ViewMode::Layout] {
                app.view.group.update(toggle_group::Event::Toggle(mode));
                let background = if dark { "dark" } else { "light" };
                let state = if pinned { "on" } else { "off" };
                let name = format!("{mode:?}-{background}-{state}");
                draw(&app, size, 1., &name);
                if pinned && std::env::var_os("WM_UI_SHOTS").is_some() {
                    app.thumb = ThumbnailMode::Compact;
                    draw(&app, size, 1.5, &format!("{name}-150"));
                    app.thumb = ThumbnailMode::Large;
                }
            }
        }
    }
    destroy_fixture(hwnd);
}

fn toolbar_point(app: &App, item: usize, fraction: f32) -> Point {
    let renderer = iced::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.));
    let mut element = app.view();
    let mut tree = Tree::new(element.as_widget());
    let root = element.as_widget_mut().layout(
        &mut tree,
        &renderer,
        &Limits::new(Size::ZERO, Size::new(1080., 760.)),
    );
    let toolbar = &root.children()[0];
    let rect = toolbar.children()[item].bounds();
    Point::new(
        toolbar.bounds().x + rect.x + rect.width * fraction,
        toolbar.bounds().y + rect.center_y(),
    )
}

#[test]
#[ignore = "requires a private Windows desktop with disposable fixtures"]
fn desktop_hidden_double_click_only_toggles_then_explicit_restore_shows_the_window() {
    let _settings = crate::app::menu_tests::IsolatedSettings::new();
    let (mut app, [hwnd]) = desktop_list();
    let target = app
        .windows
        .iter()
        .find(|win| win.hwnd == hwnd)
        .unwrap()
        .target();
    let before = win32::window_placement(hwnd).unwrap();
    app.hide_targets(&[target]).unwrap();
    let _ = app.update(Message::ShowHiddenPanel(true));
    let mut cache = Cache::default();
    let size = Size::new(1080., 760.);
    let row = container_bounds(&app, size, &format!("hidden-row-{hwnd}"));
    let restore = container_bounds(&app, size, "hidden_restore_selected").center();
    let first = click(&mut app, &mut cache, row.center_x(), row.center_y());
    assert_eq!(app.hidden_selected_targets(), [hwnd], "{first:?}");
    let second = click(&mut app, &mut cache, row.center_x(), row.center_y());
    assert_eq!(app.hidden.active_count(), 1, "{second:?}");
    assert!(app.hidden_selected.is_empty());
    assert!(win32::window_placement(hwnd).is_none());
    let disabled = click(&mut app, &mut cache, restore.x, restore.y);
    assert!(!disabled
        .iter()
        .any(|message| matches!(message, Message::HiddenRestoreSelected)));
    click(&mut app, &mut cache, row.x + 16., row.center_y());
    assert_eq!(app.hidden_selected_targets(), [hwnd]);
    let restored = click(&mut app, &mut cache, restore.x, restore.y);
    assert!(app.hidden.is_empty(), "{restored:?}");
    assert_eq!(win32::window_placement(hwnd), Some(before));
    destroy_fixture(hwnd);
}

fn hidden_scenario(count: usize) -> App {
    let mut app = scenario();
    app.query = "Fixture".into();
    app.hidden_panel = true;
    for hwnd in 1..=count {
        app.hidden
            .insert(crate::hidden::HiddenWindow::from_capture(
                hwnd,
                42,
                format!("Secret title {hwnd}"),
                "fixture.exe".into(),
                0,
                1,
                Rect::default(),
                crate::hidden::HiddenPlacement::default(),
                WindowState::Normal,
                false,
            ))
            .unwrap();
    }
    app
}

#[test]
fn hidden_panel_reuses_the_settings_column_and_keeps_actions_above_the_list() {
    for mode in [ViewMode::List, ViewMode::Layout] {
        let mut app = hidden_scenario(64);
        app.view.group.update(toggle_group::Event::Toggle(mode));
        app.language = Language::En;
        app.status = app.tr("hidden_crash_notice").repeat(4);
        app.view.tools = view::tools(app.language);
        let mut settings = scenario();
        settings.status = app.status.clone();
        settings
            .view
            .group
            .update(toggle_group::Event::Toggle(mode));
        settings.language = app.language;
        settings.view.tools = view::tools(app.language);
        settings.settings = Some(view::Section::ForegroundHotKey);
        for size in [Size::new(480., 320.), Size::new(1080., 760.)] {
            let panel = container_bounds(&app, size, "hidden-panel");
            let list = container_bounds(&app, size, "side-panel");
            let reference = container_bounds(&settings, size, "side-panel");
            assert_eq!((panel.x, panel.width), (reference.x, reference.width));
            assert_eq!(panel.y + panel.height, reference.y + reference.height);
            let row = container_bounds(&app, size, "hidden-row-1");
            let restore = container_bounds(&app, size, "hidden_restore_all");
            let selected = container_bounds(&app, size, "hidden_restore_selected");
            assert!(selected.x + selected.width <= restore.x);
            assert_eq!(selected.y, restore.y);
            assert!(restore.y + restore.height <= list.y);
            assert!(
                list.height >= row.height + 16.,
                "{mode:?} {size:?}: {panel:?} {list:?} {row:?}"
            );
        }
    }
}

#[test]
fn hidden_panel_wheel_scrolls_only_the_list_and_back_returns_to_actions() {
    for mode in [ViewMode::List, ViewMode::Layout] {
        let mut app = hidden_scenario(64);
        app.view.group.update(toggle_group::Event::Toggle(mode));
        let size = Size::new(1080., 760.);
        let list = container_bounds(&app, size, "side-panel");
        let back = container_bounds(&app, size, "back").center();
        let mut cache = Cache::default();
        let messages = send(&mut app, &mut cache, list.center(), &[wheel(-3000.)]);
        assert!(!messages
            .iter()
            .any(|message| matches!(message, Message::LayoutScroll(_) | Message::ListScrolled(_))));
        let mut renderer = iced::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.));
        let mut ui = UserInterface::build(app.view(), size, cache, &mut renderer);
        let mut scroll = SideScroll::default();
        ui.operate(&renderer, &mut scroll);
        assert!(scroll.limit > 0. && (scroll.limit - scroll.offset).abs() < 1.);
        cache = ui.into_cache();
        click(&mut app, &mut cache, back.x, back.y);
        assert!(!app.hidden_panel);
        // The old widget tree can still emit an action after the close event.
        let _ = app.update(Message::HiddenRestoreAll);
        assert_eq!(app.query, "Fixture");
        assert_eq!(app.hidden.active_count(), 64);
    }
}

#[test]
fn hidden_panel_selection_and_focus_end_on_sidebar_switch_but_undo_survives() {
    let mut app = hidden_scenario(2);
    app.last_hidden.push(app.hidden.get(1).unwrap().id());
    let mut cache = Cache::default();
    for (hwnd, checkbox) in [(1, false), (2, true)] {
        let row = container_bounds(&app, Size::new(1080., 760.), &format!("hidden-row-{hwnd}"));
        let x = if checkbox {
            row.x + 16.
        } else {
            row.center_x()
        };
        click(&mut app, &mut cache, x, row.center_y());
    }
    assert_eq!(app.hidden_selected_targets(), [1, 2]);
    let settings = toolbar_point(&app, 5, 0.35);
    click(&mut app, &mut cache, settings.x, settings.y);
    assert!(app.settings.is_some() && !app.hidden_panel);
    assert!(app.hidden_selected.is_empty());
    assert!(app.hidden_has_undo());
    assert_eq!(app.query, "Fixture");
    assert_eq!(app.selected, Some(11));
}

#[test]
fn hidden_trigger_has_transparent_rest_hover_feedback_and_a_tooltip() {
    let app = scenario();
    let size = Size::new(1080., 760.);
    let point = toolbar_point(&app, 4, 0.5);
    let inset = toolbar_point(&app, 4, 0.1);
    let rest = draw(&app, size, 1., "hidden-rest");
    let hovered = draw_at(
        &app,
        size,
        1.,
        "hidden-hover",
        mouse::Cursor::Available(point),
    );
    let pixel =
        |image: &[u8], p: Point| pixel_at(image, Size::new(1080, 760), p.x as u32, p.y as u32);
    assert_eq!(pixel(&rest, inset), pixel(&rest, Point::ORIGIN));
    assert_ne!(pixel(&rest, inset), pixel(&hovered, inset));
    let below = (point.y as usize + 22) * 1080 * 4;
    assert!(
        rest[below..] != hovered[below..],
        "expected tooltip below trigger"
    );
}

#[test]
#[ignore = "requires isolated settings on a private desktop"]
fn arrange_checkboxes_update_preview_with_mouse_and_batched_keyboard() {
    use iced::keyboard::{key::Named, Key, Modifiers};
    let _profile = IsolatedSettings::new();
    let (mut app, [zoom, mini]) = desktop_list::<2>();
    win32::apply_window_action(zoom, WindowAction::Maximize).unwrap();
    win32::apply_window_action(mini, WindowAction::Minimize).unwrap();
    for hwnd in [zoom, mini] {
        let _ = app.sync_window(hwnd, win32::window_placement(hwnd));
    }
    let before = app.windows.clone();
    app.select_window(zoom, false);
    app.preview_arrange_current(LayoutTemplate::Tile);
    let counts = |app: &App| {
        let p = app.arrange_preview.as_ref().unwrap();
        let tree = app.accessibility_tree();
        let enabled = tree.nodes[tree.find("window-move:arrange:confirm").unwrap()].enabled;
        (p.participants.len(), p.skipped.len(), enabled)
    };
    assert_eq!(counts(&app), (0, 2, false));
    let mut cache = Cache::default();
    let size = Size::new(1080., 760.);
    let bounds = container_bounds(&app, size, "arrange-maximized");
    let events = [Named::Space, Named::Tab, Named::Space]
        .map(|name| key(Key::Named(name), Modifiers::empty()));
    send(&mut app, &mut cache, Point::ORIGIN, &events);
    assert_eq!(counts(&app), (2, 0, true));
    assert_eq!(container_bounds(&app, size, "arrange-maximized"), bounds);
    let tree = app.accessibility_tree();
    let minimized = &tree.nodes[tree.find("window-move:arrange:minimized").unwrap()];
    assert!(minimized.focused && minimized.selected);
    send(
        &mut app,
        &mut cache,
        Point::ORIGIN,
        &[key(Key::Named(Named::Tab), Modifiers::SHIFT)],
    );
    let tree = app.accessibility_tree();
    assert!(tree.nodes[tree.find("window-move:arrange:maximized").unwrap()].focused);
    click(&mut app, &mut cache, bounds.x + 10., bounds.center_y());
    assert_eq!(counts(&app), (1, 1, false));
    assert_eq!(app.arrange_preview.as_ref().unwrap().skipped[0].hwnd, zoom);
    let _ = app.update(Message::ConfirmArrange);
    assert!(app.last_move.is_none());
    assert_eq!(app.windows, before);
    let saved = crate::settings::load().serialize();
    assert!(saved.contains("arrange_maximized=false"));
    assert!(saved.contains("arrange_minimized=true"));
    assert!(App::new(&[]).arrange_options.minimized);
    let _ = app.update(Message::ShowOffscreenPanel(true));
    let events = [key(Key::Named(Named::Space), Modifiers::empty())];
    let messages = send(&mut app, &mut cache, Point::ORIGIN, &events);
    assert!(!messages
        .iter()
        .any(|m| matches!(m, Message::ArrangeToggle(_))));
    let _ = app.apply_defaults(&crate::settings::Settings::default());
    assert_eq!(app.arrange_options, Default::default());
    destroy_fixture(zoom);
    destroy_fixture(mini);
}

#[test]
fn hidden_panel_batched_navigation_activates_selected_instead_of_all() {
    use iced::keyboard::{key::Named, Key, Modifiers};
    let mut app = hidden_scenario(3);
    let mut renderer = iced::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.));
    let mut ui = UserInterface::build(
        app.view(),
        Size::new(1080., 760.),
        Cache::default(),
        &mut renderer,
    );
    let events = [
        Named::Tab,
        Named::Space,
        Named::End,
        Named::Space,
        Named::Tab,
        Named::Enter,
    ]
    .map(|name| key(Key::Named(name), Modifiers::empty()));
    let mut messages = Vec::new();
    let _ = ui.update(
        &events,
        mouse::Cursor::Unavailable,
        &mut renderer,
        &mut clipboard::Null,
        &mut messages,
    );
    drop(ui);
    // Check the routed action without running a native restore on fixture handles.
    let mut restored = false;
    for message in messages {
        match message {
            Message::HiddenRestoreSelected => restored = true,
            Message::HiddenRestoreAll | Message::Shortcut(_) => panic!("unexpected {message:?}"),
            Message::HiddenFocus(_) | Message::HiddenPress(_) => {
                let _ = app.update(message);
            }
            _ => {}
        }
    }
    assert!(restored);
    assert_eq!(app.hidden_selected_targets(), [1, 3]);
}

#[test]
fn hidden_panel_keeps_focus_during_ime_and_blocks_main_window_commands() {
    use iced::advanced::input_method::Event as Ime;
    use iced::keyboard::{key::Named, Key, Modifiers};
    let mut app = hidden_scenario(2);
    let mut cache = Cache::default();
    let events = [
        key(Key::Named(Named::ArrowDown), Modifiers::empty()),
        key(
            Key::Character("m".into()),
            Modifiers::CTRL | Modifiers::SHIFT,
        ),
        iced::Event::InputMethod(Ime::Opened),
        key(Key::Named(Named::Escape), Modifiers::empty()),
        iced::Event::InputMethod(Ime::Closed),
        key(Key::Named(Named::Enter), Modifiers::empty()),
    ];
    let messages = send(&mut app, &mut cache, Point::ORIGIN, &events);
    assert!(app.hidden_panel && app.hidden_selected.is_empty());
    assert!(!messages
        .iter()
        .any(|message| matches!(message, Message::Shortcut(_))));
    let tree = app.accessibility_tree();
    assert!(tree.nodes[tree.find("hidden:row:1").unwrap()].focused);
}

#[test]
fn hidden_panel_empty_single_and_full_keyboard_navigation() {
    use iced::keyboard::{key::Named, Key, Modifiers};
    let press = |name| key(Key::Named(name), Modifiers::empty());
    for count in [0, 1, 64] {
        let mut app = hidden_scenario(count);
        let mut cache = Cache::default();
        let point = Point::new(0., 0.);
        let _ = app.update(Message::HiddenRestoreSelected);
        assert!(app.status.is_empty());
        let tree = app.accessibility_tree();
        let selected = tree.find("hidden:restore-selected").unwrap();
        let all = tree.find("hidden:restore-all").unwrap();
        assert!(!tree.nodes[selected].enabled);
        assert_eq!(tree.nodes[all].enabled, count > 0);
        if count > 0 {
            send(
                &mut app,
                &mut cache,
                point,
                &[press(Named::Tab), press(Named::Space)],
            );
            assert_eq!(app.hidden_selected_targets(), [1]);
            let tree = app.accessibility_tree();
            assert!(tree.nodes[selected].enabled);
            let row = &tree.nodes[tree.find("hidden:row:1").unwrap()];
            assert!(row.focused && row.selected);
            assert!(tree.nodes[tree.find("hidden:list").unwrap()]
                .name
                .contains('1'));
            if count == 64 {
                send(
                    &mut app,
                    &mut cache,
                    point,
                    &[press(Named::End), press(Named::Enter)],
                );
                assert_eq!(app.hidden_selected_targets(), [1, 64]);
            }
            send(&mut app, &mut cache, point, &[press(Named::Tab)]);
            assert!(app.accessibility_tree().nodes[selected].focused);
            send(&mut app, &mut cache, point, &[press(Named::Tab)]);
            assert!(app.accessibility_tree().nodes[all].focused);
        } else {
            assert!(tree
                .nodes
                .iter()
                .any(|node| node.name == app.tr("hidden_empty")));
        }
        send(&mut app, &mut cache, point, &[press(Named::Tab)]);
        let tree = app.accessibility_tree();
        assert!(!tree
            .nodes
            .iter()
            .any(|node| node.automation_id.starts_with("hidden:") && node.focused));
        send(
            &mut app,
            &mut cache,
            point,
            &[key(Key::Named(Named::Tab), Modifiers::SHIFT)],
        );
        assert!(
            app.accessibility_tree().nodes[if count == 0 {
                tree.find("hidden:back").unwrap()
            } else {
                all
            }]
            .focused
        );
        send(&mut app, &mut cache, point, &[press(Named::Escape)]);
        assert!(!app.hidden_panel);
        assert_eq!(app.query, "Fixture");
        assert_eq!(app.selected, Some(11));
    }
}

#[test]
fn hidden_keyboard_reveals_the_last_and_first_rows_on_a_narrow_window() {
    use iced::advanced::widget::operation::Outcome;
    use iced::futures::executor::block_on_stream;
    use iced::keyboard::key::Named;
    use iced_runtime::{task, Action};

    let mut app = hidden_scenario(64);
    let mut renderer = iced::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.));
    let mut cache = Cache::default();
    for (key, hwnd) in [(Named::End, 64), (Named::Home, 1)] {
        let focus = app.hidden_row_focus(app.hidden_focus, key);
        let task = app.update(Message::HiddenFocus(focus));
        let mut ui = UserInterface::build(app.view(), Size::new(480., 320.), cache, &mut renderer);
        let mut before = shortcuts::Reveal::hidden_row(hwnd);
        ui.operate(&renderer, &mut before);
        assert!(!before.is_visible());
        let mut stream = block_on_stream(task::into_stream(task).unwrap());
        let Some(Action::Widget(mut reveal)) = stream.next() else {
            panic!("missing keyboard reveal");
        };
        ui.operate(&renderer, reveal.as_mut());
        let Outcome::Chain(mut scroll) = reveal.finish() else {
            panic!("row {hwnd} not found");
        };
        ui.operate(&renderer, scroll.as_mut());
        let mut after = shortcuts::Reveal::hidden_row(hwnd);
        ui.operate(&renderer, &mut after);
        assert!(after.is_visible(), "row {hwnd}");
        cache = ui.into_cache();
    }
}

#[test]
fn hidden_panel_masks_titles_in_rendering_and_accessibility() {
    use crate::app::a11y::A11yRole;
    let mut app = hidden_scenario(1);
    let tree = app.accessibility_tree();
    assert_eq!(
        tree.nodes[tree.find("hidden:list").unwrap()].role,
        A11yRole::List
    );
    let row = &tree.nodes[tree.find("hidden:row:1").unwrap()];
    assert_eq!(row.role, A11yRole::CheckBox);
    assert_eq!(row.name, "Secret title 1");
    let size = Size::new(480., 320.);
    for (lang, mode, scale) in [
        (Language::ZhCn, PrivacyMode::Hidden, 1.),
        (Language::ZhTw, PrivacyMode::Glass, 1.5),
        (Language::En, PrivacyMode::Hidden, 2.),
    ] {
        app.language = lang;
        app.privacy_mode = mode;
        let tree = app.accessibility_tree();
        let row = &tree.nodes[tree.find("hidden:row:1").unwrap()];
        assert_eq!(row.name, "••••");
        assert!(!tree.nodes.iter().any(|node| node.name.contains("Secret")));
        let first = draw(&app, size, scale, "hidden-masked");
        let mut entry = app.hidden.remove(1).unwrap();
        entry.title.push_str(" — Different document");
        app.hidden.insert(entry).unwrap();
        assert!(first == draw(&app, size, scale, "hidden-renamed"));
        app.privacy_mode = PrivacyMode::Normal;
        assert!(first != draw(&app, size, scale, "hidden-unmasked"));
    }
}

#[test]
fn hidden_panel_leaves_main_list_search_and_menu_interactive() {
    use iced::keyboard::{key::Named, Key, Modifiers};
    let mut app = scenario();
    let mut cache = Cache::default();
    let trigger = toolbar_point(&app, 4, 0.5);
    click(&mut app, &mut cache, trigger.x, trigger.y);
    assert!(app.hidden_panel);
    let point = Point::new(130., 120.);
    send(
        &mut app,
        &mut cache,
        point,
        &[
            key(Key::Character("f".into()), Modifiers::CTRL),
            iced::Event::InputMethod(iced::advanced::input_method::Event::Commit(
                "Fixture".into(),
            )),
        ],
    );
    assert_eq!(app.query, "Fixture");
    assert!(app.hidden_panel);
    let clicked = click(&mut app, &mut cache, point.x, point.y);
    assert!(
        clicked
            .iter()
            .any(|msg| matches!(msg, Message::ListDragStart(11, ..))),
        "{clicked:?}"
    );
    let _ = app.handle_shortcut(shortcuts::Shortcut::Next, true);
    assert_eq!(app.selected, Some(22));
    let pressed = send(
        &mut app,
        &mut cache,
        point,
        &[iced::Event::Mouse(ButtonPressed(Button::Right))],
    );
    assert!(app.menu.state.is_open(), "{pressed:?}");
    send(
        &mut app,
        &mut cache,
        point,
        &[key(Key::Named(Named::Escape), Modifiers::empty())],
    );
    assert!(!app.menu.state.is_open());
    assert!(app.hidden_panel);
    let _ = app.handle_shortcut(shortcuts::Shortcut::Escape, true);
    assert!(!app.hidden_panel);
    assert_eq!(app.query, "Fixture");
}

#[test]
fn hidden_panel_trigger_and_sidebar_are_exposed_together_in_all_languages() {
    for (language, open, close) in [
        (Language::ZhCn, "查看已隐藏窗口", "关闭已隐藏窗口列表"),
        (Language::ZhTw, "查看已隱藏視窗", "關閉已隱藏視窗清單"),
        (
            Language::En,
            "View hidden windows",
            "Close hidden windows list",
        ),
    ] {
        let mut app = scenario();
        app.language = language;
        app.view.tools = view::tools(language);
        let trigger = toolbar_point(&app, 4, 0.5);
        let mut cache = Cache::default();
        for (expanded, label) in [(false, open), (true, close)] {
            let tree = app.accessibility_tree();
            let button = &tree.nodes[tree.find("window-move:toolbar:hidden").unwrap()];
            assert_eq!(button.name, format!("{label} (0)"));
            assert_eq!(button.expanded, Some(expanded));
            assert!(tree.find("window-move:search").is_some());
            assert!(tree.find("window-move:window-list").is_some());
            if expanded {
                let side = tree.find("window-move:side-panel").unwrap();
                assert_eq!(
                    tree.nodes[tree.find("hidden:panel").unwrap()].parent,
                    Some(side)
                );
                assert!(tree.find("hidden:empty").is_some());
                assert!(tree.find("window-move:action:move-to-cursor").is_none());
            }
            click(&mut app, &mut cache, trigger.x, trigger.y);
            assert_ne!(app.hidden_panel, expanded);
        }
    }
}

#[test]
fn toolbar_actions_do_not_jump_when_switching_panels() {
    let mut app = scenario();
    let mut cache = Cache::default();
    let settings = toolbar_point(&app, 5, 0.35);
    let offscreen = toolbar_point(&app, 5, 0.16);
    let opened = click(&mut app, &mut cache, settings.x, settings.y);
    assert!(app.settings.is_some(), "{opened:?}");
    click(&mut app, &mut cache, settings.x, settings.y);
    assert!(app.settings.is_none());
    click(&mut app, &mut cache, offscreen.x, offscreen.y);
    assert!(app.offscreen_panel);
    let hidden = toolbar_point(&app, 4, 0.5);
    click(&mut app, &mut cache, hidden.x, hidden.y);
    assert!(app.hidden_panel && !app.offscreen_panel && app.settings.is_none());
    click(&mut app, &mut cache, offscreen.x, offscreen.y);
    assert!(app.offscreen_panel && !app.hidden_panel);
    click(&mut app, &mut cache, settings.x, settings.y);
    click(&mut app, &mut cache, hidden.x, hidden.y);
    assert!(app.hidden_panel && !app.offscreen_panel && app.settings.is_none());
}

#[test]
fn right_click_cancels_an_active_picker_without_opening_the_row_menu() {
    let mut app = scenario();
    let mut cache = Cache::default();
    let point = Point::new(162., 108.);
    let position = Point::new(200., 110.);
    send(
        &mut app,
        &mut cache,
        point,
        &[iced::Event::Mouse(ButtonPressed(Button::Left))],
    );
    send(
        &mut app,
        &mut cache,
        position,
        &[iced::Event::Mouse(mouse::Event::CursorMoved { position })],
    );
    assert!(app.list_drag_panel.is_some());
    send(
        &mut app,
        &mut cache,
        position,
        &[iced::Event::Mouse(ButtonPressed(Button::Right))],
    );
    assert!(app.drag.is_none());
    assert!(app.list_drag_panel.is_none());
    assert!(!app.menu.state.is_open());
}

#[test]
fn list_press_tracks_the_real_pointer_and_release_without_an_overlay() {
    let mut app = scenario();
    let mut cache = Cache::default();
    let origin = Point::new(162., 108.);
    send(
        &mut app,
        &mut cache,
        origin,
        &[iced::Event::Mouse(ButtonPressed(Button::Left))],
    );
    assert!(app
        .drag
        .as_ref()
        .is_some_and(|drag| drag.list && !drag.moved));
    let position = Point::new(164., 108.);
    send(
        &mut app,
        &mut cache,
        position,
        &[iced::Event::Mouse(mouse::Event::CursorMoved { position })],
    );
    assert!(!app.drag.as_ref().unwrap().moved);
    let position = Point::new(530., 120.);
    send(
        &mut app,
        &mut cache,
        position,
        &[iced::Event::Mouse(mouse::Event::CursorMoved { position })],
    );
    assert!(app.drag.as_ref().unwrap().moved);
    draw(&app, Size::new(1080., 760.), 1., "drag");
    let panel = app.list_drag_panel.as_ref().expect("two displays");
    assert_eq!(panel.cards.len(), 2, "first drag in a fresh list view");
    assert!(panel.area.x > 0. && panel.area.y > 0., "{panel:?}");
    send(
        &mut app,
        &mut cache,
        Point::new(900., 140.),
        &[iced::Event::Mouse(mouse::Event::ButtonReleased(
            Button::Left,
        ))],
    );
    assert!(app.drag.is_none());
    assert!(app.list_drag_panel.is_none());
    assert!(app.status.is_empty());
}

#[test]
#[ignore = "requires a private Windows desktop with disposable fixtures"]
fn desktop_double_click_restores_activates_and_refreshes_stale_targets() {
    for mode in [ViewMode::List, ViewMode::Layout] {
        let (mut app, [hwnd, other]) = desktop_list();
        app.windows.retain(|window| window.hwnd == hwnd);
        app.view.group.update(toggle_group::Event::Toggle(mode));
        let mut cache = Cache::default();
        win32::apply_window_action(hwnd, WindowAction::Minimize).unwrap();
        let _ = app.sync_window(hwnd, win32::window_placement(hwnd));
        assert_eq!(app.windows[0].state, WindowState::Minimized);
        let position = |app: &mut App, cache: &mut Cache| {
            if mode == ViewMode::List {
                return Point::new(145., 105.);
            }
            send(
                app,
                cache,
                Point::ORIGIN,
                &[iced::Event::Window(iced::window::Event::RedrawRequested(
                    iced::time::Instant::now(),
                ))],
            );
            if let Some(row) = app.layout_strips().first() {
                // The full manager has an 8 px inset and a 46 px toolbar.
                return Point::new(
                    (8 + row.bounds.left + crate::layout::strip::LABEL + 16) as f32,
                    (54 + row.bounds.top + 19) as f32,
                );
            }
            let card = crate::layout::layout_card_rect(&app.windows[0], &app.layout_geo().0);
            Point::new(card.left as f32 + 28., card.top as f32 + 67.)
        };
        let point = position(&mut app, &mut cache);
        let once = click(&mut app, &mut cache, point.x, point.y);
        assert_eq!(app.selected, Some(hwnd), "{mode:?} {point:?} {once:?}");
        assert!(app.drag.is_none(), "left release lost in {mode:?}");
        assert_eq!(
            win32::window_placement(hwnd).unwrap().state,
            WindowState::Minimized
        );
        let twice = click(&mut app, &mut cache, point.x, point.y);
        assert_eq!(
            win32::window_placement(hwnd).unwrap().state,
            WindowState::Normal,
            "{mode:?} {twice:?}"
        );
        assert_eq!(app.windows[0].state, WindowState::Normal);
        println!(
            "{mode:?} restored, foreground={} status={}",
            win32::is_foreground(hwnd),
            app.status
        );
        assert_eq!(
            app.status,
            app.tr(if win32::is_foreground(hwnd) {
                "activated"
            } else {
                "activation_failed"
            })
        );
        assert_eq!(app.foreground, win32::foreground_window_target());
        if win32::is_foreground(hwnd) {
            assert_eq!(app.foreground, Some(app.windows[0].target()));
        }
        let point = position(&mut app, &mut cache);
        let first = click(&mut app, &mut cache, point.x, point.y);
        assert!(app.last_click.is_some(), "{mode:?} {first:?}");
        destroy_fixture(hwnd);
        let second = click(&mut app, &mut cache, point.x, point.y);
        assert_eq!(
            app.status,
            app.tr("target_stale"),
            "{mode:?} {first:?} {second:?}"
        );
        assert!(!app.windows.iter().any(|w| w.hwnd == hwnd));
        destroy_fixture(other);
    }
}

#[test]
fn template_menu_does_not_follow_a_recycled_window_handle() {
    let mut app = scenario();
    open_templates(&mut app);
    app.windows[0].pid += 1;
    let _ = app.update(Message::Menu(
        app.menu.generation,
        context_menu::Event::Menu(dropdown_menu::Event::Activate(MenuItem::Template(
            LayoutTemplate::LeftHalf,
        ))),
    ));
    assert_eq!(app.status, app.tr("target_stale"));
    assert!(app.last_move.is_none());
}

#[test]
fn long_list_keeps_scroll_offset_during_drag_and_filters_after_scrolling() {
    for (thumb, privacy_mode) in [
        (ThumbnailMode::Large, PrivacyMode::Normal),
        (ThumbnailMode::Small, PrivacyMode::Glass),
        (ThumbnailMode::Compact, PrivacyMode::Hidden),
    ] {
        let mut app = scenario();
        app.thumb = thumb;
        app.privacy_mode = privacy_mode;
        check_long_list(app);
    }
}

fn check_long_list(mut app: App) {
    let mut fixture = app.windows[0].clone();
    app.windows = (1..=200)
        .map(|index| {
            fixture.hwnd = index;
            fixture.title = format!("Test {index}");
            fixture.clone()
        })
        .collect();
    let mut cache = Cache::default();
    if std::env::var_os("WM_UI_SHOTS").is_some() {
        draw(
            &app,
            Size::new(1080., 760.),
            1.,
            &format!("many-{:?}", app.thumb),
        );
    }
    let point = Point::new(160., 130.);
    send(&mut app, &mut cache, point, &[wheel(-2200.)]);
    let before = app.list_scroll_y;
    assert!(before > 1000.);
    assert!(app.previews.requests.is_empty());
    send(
        &mut app,
        &mut cache,
        point,
        &[iced::Event::Mouse(ButtonPressed(Button::Left))],
    );
    let picked = app.selected.unwrap();
    assert!(picked > 10);
    let position = Point::new(410., 300.);
    send(
        &mut app,
        &mut cache,
        position,
        &[iced::Event::Mouse(mouse::Event::CursorMoved { position })],
    );
    send(
        &mut app,
        &mut cache,
        Point::new(930., 140.),
        &[iced::Event::Mouse(mouse::Event::ButtonReleased(
            Button::Left,
        ))],
    );
    click(&mut app, &mut cache, point.x, point.y);
    assert_eq!(app.selected, Some(picked));
    assert_eq!(app.list_scroll_y, before);
    let _ = app.update(Message::Query("Test 199".to_string()));
    click(&mut app, &mut cache, point.x, point.y);
    assert_eq!(app.selected, Some(199));
}

#[test]
#[ignore = "requires a private Windows desktop with disposable fixtures"]
fn desktop_template_batch_rechecks_every_window_before_moving_any() {
    let (mut app, [one, two]) = desktop_list();
    let first = win32::window_placement(one);
    app.select_window(one, false);
    app.select_window(two, true);
    app.preview_batch_template(LayoutTemplate::RightHalf);
    win32::apply_window_action(two, WindowAction::Minimize).unwrap();
    let _ = app.confirm_batch();
    assert_eq!(first, win32::window_placement(one));
    assert_eq!(
        win32::window_placement(two).unwrap().state,
        WindowState::Minimized
    );
    assert!(app.last_move.is_none());
    destroy_fixture(one);
    destroy_fixture(two);
}

#[test]
#[ignore = "requires a private Windows desktop with disposable fixtures"]
fn desktop_list_drop_and_recover_offscreen() {
    for mode in [ThumbnailMode::Large, ThumbnailMode::Compact] {
        check_list_drop(mode);
    }
}

fn check_list_drop(mode: ThumbnailMode) {
    let (mut app, [one, two]) = desktop_list();
    app.thumb = mode;
    let first = win32::window_placement(one);
    let other = win32::window_placement(two);
    let mut cache = Cache::default();
    let size = Size::new(1080., 760.);
    app.layout_viewport = size;
    let point = Point::new(165., 120.);
    send(
        &mut app,
        &mut cache,
        point,
        &[iced::Event::Mouse(ButtonPressed(Button::Left))],
    );
    let position = Point::new(155., 172.);
    send(
        &mut app,
        &mut cache,
        position,
        &[iced::Event::Mouse(mouse::Event::CursorMoved { position })],
    );
    let target = if let Some(panel) = app.list_drag_panel.clone() {
        let point = panel
            .cards
            .iter()
            .find(|card| card.screen != app.windows.iter().find(|w| w.hwnd == one).unwrap().screen)
            .expect("other screen card")
            .rect
            .center();
        send(
            &mut app,
            &mut cache,
            point,
            &[iced::Event::Mouse(mouse::Event::CursorMoved {
                position: point,
            })],
        );
        point
    } else {
        assert_eq!(app.screens.len(), 1, "multi-screen desktop needs a panel");
        position
    };
    let messages = send(
        &mut app,
        &mut cache,
        target,
        &[iced::Event::Mouse(mouse::Event::ButtonReleased(
            Button::Left,
        ))],
    );
    if app.screens.len() <= 1 {
        send(
            &mut app,
            &mut cache,
            position,
            &[iced::Event::Mouse(mouse::Event::ButtonReleased(
                Button::Left,
            ))],
        );
    }
    if app.screens.len() <= 1 && win32::window_placement(one) == first {
        app.layout_viewport = Size::new(1080., 760.);
        let target = app.screens[0].target();
        let _ = app.update(Message::ListDragStart(one, 165., 120.));
        let _ = app.update(Message::ListDragMove(155., 172.));
        let work = app.update(Message::ListDropTarget(target));
        use iced::futures::executor::block_on_stream;
        use iced_runtime::{task, Action};
        if let Some(stream) = task::into_stream(work) {
            for event in block_on_stream(stream) {
                if let Action::Output(message) = event {
                    let _ = app.update(message);
                }
            }
        }
        send(
            &mut app,
            &mut cache,
            position,
            &[iced::Event::Mouse(mouse::Event::ButtonReleased(
                Button::Left,
            ))],
        );
    }
    assert_ne!(first, win32::window_placement(one), "{messages:?}");
    assert!(!app.menu.state.is_open());
    let _ = app.undo_move();
    assert_eq!(first, win32::window_placement(one));
    let x = app.screens.iter().map(|s| s.rect.right).max().unwrap() + 200;
    let shifted = win32::move_window(one, x, 120).unwrap();
    let _ = app.sync_window(one, Some(shifted));
    app.selected = None;
    app.offscreen_panel = true;
    assert_eq!(app.offscreen_candidates().len(), 1);
    let recovered = click(&mut app, &mut cache, 928., 118.);
    assert_eq!(app.selected, Some(one), "{recovered:?}");
    assert!(
        app.offscreen_candidates().is_empty(),
        "{recovered:?} {}",
        app.status
    );
    assert_eq!(other, win32::window_placement(two));
    destroy_fixture(one);
    destroy_fixture(two);
}

#[test]
fn opening_settings_starts_at_the_top_after_scrolling_actions() {
    let mut app = scenario();
    let mut cache = Cache::default();
    send(
        &mut app,
        &mut cache,
        Point::new(922., 310.),
        &[wheel(-2500.)],
    );
    let settings = toolbar_point(&app, 5, 0.35);
    click(&mut app, &mut cache, settings.x, settings.y);
    assert!(app.settings.is_some());
    let mut renderer = iced::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.));
    let mut ui = UserInterface::build(app.view(), Size::new(1080., 760.), cache, &mut renderer);
    let mut scroll = SideScroll::default();
    ui.operate(&renderer, &mut scroll);
    assert!(scroll.limit > 0.);
    assert_eq!(scroll.offset, 0.);
}

#[test]
fn interrupted_click_or_drag_does_not_arm_activation() {
    for mode in [ViewMode::List, ViewMode::Layout] {
        let mut app = scenario();
        app.view.group.update(toggle_group::Event::Toggle(mode));
        let mut cache = Cache::default();
        send(
            &mut app,
            &mut cache,
            Point::ORIGIN,
            &[iced::Event::Window(iced::window::Event::RedrawRequested(
                iced::time::Instant::now(),
            ))],
        );
        let point = if mode == ViewMode::List {
            Point::new(150., 105.)
        } else {
            let card = crate::layout::layout_card_rect(&app.windows[0], &app.layout_geo().0);
            Point::new(card.left as f32 + 30., card.top as f32 + 80.)
        };
        click(&mut app, &mut cache, point.x, point.y);
        assert!(app.last_click.is_some(), "{mode:?}");
        let _ = app.update(Message::ControlPressed(true));
        click(&mut app, &mut cache, point.x, point.y);
        assert!(app.last_click.is_none() && app.drag.is_none());
        let _ = app.update(Message::ControlPressed(false));
        click(&mut app, &mut cache, point.x, point.y);
        let _ = app.update(Message::Blur);
        assert!(app.last_click.is_none());
        click(&mut app, &mut cache, point.x, point.y);
        send(
            &mut app,
            &mut cache,
            point,
            &[iced::Event::Mouse(ButtonPressed(Button::Right))],
        );
        assert!(app.last_click.is_none() && app.menu.state.is_open());
        app.menu.cancel();
        send(
            &mut app,
            &mut cache,
            point,
            &[iced::Event::Mouse(ButtonPressed(Button::Left))],
        );
        let _ = app.update(Message::CardReleased(Point::new(point.x + 4., point.y)));
        assert!(app.last_click.is_none() && app.drag.is_none());
    }
}

#[test]
fn narrow_batch_preview_keeps_confirmation_and_cancellation_visible() {
    for language in [Language::ZhCn, Language::ZhTw, Language::En] {
        let mut app = scenario();
        app.language = language;
        app.view = ViewSelector::new(language, app.view.mode(), app.view.theme());
        app.select_window(11, false);
        app.select_window(22, true);
        app.preview_batch_template(LayoutTemplate::QuadrantBottomRight);
        let renderer = iced::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.));
        let mut view = app.view();
        let mut tree = Tree::new(view.as_widget());
        let root = view.as_widget_mut().layout(
            &mut tree,
            &renderer,
            &Limits::new(Size::ZERO, Size::new(480., 320.)),
        );
        let panel = &root.children()[1].children()[1];
        let buttons = panel.children().last().unwrap();
        assert_eq!(buttons.children().len(), 2);
        for item in buttons.children() {
            let bounds = item.bounds();
            assert!(bounds.height >= 28. && bounds.width >= 40.);
            assert!(buttons.bounds().y + bounds.y + bounds.height <= panel.size().height);
        }
    }
}

fn key(key: iced::keyboard::Key, modifiers: iced::keyboard::Modifiers) -> iced::Event {
    use iced::keyboard;
    iced::Event::Keyboard(keyboard::Event::KeyPressed {
        key: key.clone(),
        modified_key: key,
        modifiers,
        repeat: false,
        text: None,
        location: keyboard::Location::Standard,
        physical_key: keyboard::key::Physical::Unidentified(
            keyboard::key::NativeCode::Unidentified,
        ),
    })
}

#[test]
fn close_choices_follow_tab_in_the_same_input_batch() {
    use crate::settings::CloseAction;
    use iced::keyboard::{key::Named, Key, Modifiers};
    let mut app = scenario();
    app.settings = Some(view::Section::ForegroundHotKey);
    let mut renderer = iced::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.));
    let mut ui = UserInterface::build(
        app.view(),
        Size::new(1080., 760.),
        Cache::default(),
        &mut renderer,
    );
    let mut select = |modifiers| {
        let mut messages = Vec::new();
        let _ = ui.update(
            &[
                key(Key::Named(Named::Tab), modifiers),
                key(Key::Named(Named::Space), Modifiers::empty()),
            ],
            mouse::Cursor::Unavailable,
            &mut renderer,
            &mut clipboard::Null,
            &mut messages,
        );
        messages.into_iter().find_map(|message| match message {
            Message::CloseActionSelected(action) => Some(action),
            _ => None,
        })
    };
    assert_eq!(
        (0..32).find_map(|_| select(Modifiers::empty())),
        Some(CloseAction::Tray)
    );
    assert_eq!(select(Modifiers::empty()), Some(CloseAction::Exit));
    assert_eq!(select(Modifiers::SHIFT), Some(CloseAction::Tray));
}

#[test]
fn combined_focus_menu_and_ctrl_selection() {
    use iced::keyboard::{self, key::Named, Key, Modifiers};
    let mut app = scenario();
    let size = Size::new(1080., 760.);
    let mut cache = Cache::default();
    let point = Point::new(130., 120.);
    send(
        &mut app,
        &mut cache,
        point,
        &[
            key(Key::Character("f".into()), Modifiers::CTRL),
            iced::Event::InputMethod(iced::advanced::input_method::Event::Commit(
                "Fixture".into(),
            )),
        ],
    );
    assert_eq!(app.query, "Fixture");
    click(&mut app, &mut cache, point.x, point.y);
    send(
        &mut app,
        &mut cache,
        point,
        &[iced::Event::Mouse(ButtonPressed(Button::Right))],
    );
    for named in [Named::ArrowDown, Named::ArrowDown, Named::ArrowUp] {
        send(
            &mut app,
            &mut cache,
            point,
            &[key(Key::Named(named), Modifiers::empty())],
        );
    }
    assert_eq!(app.menu.state.menu().highlighted(), Some(MenuItem::Screens));
    draw(&app, size, 1., "combo-menu");
    send(
        &mut app,
        &mut cache,
        point,
        &[key(Key::Named(Named::Escape), Modifiers::empty())],
    );
    assert!(!app.menu.state.is_open());
    assert_eq!(app.query, "Fixture");
    let ctrl = [
        iced::Event::Keyboard(keyboard::Event::ModifiersChanged(Modifiers::CTRL)),
        iced::Event::Mouse(ButtonPressed(Button::Left)),
        iced::Event::Mouse(mouse::Event::ButtonReleased(Button::Left)),
        iced::Event::Keyboard(keyboard::Event::ModifiersChanged(Modifiers::empty())),
    ];
    send(&mut app, &mut cache, Point::new(130., 230.), &ctrl);
    assert_eq!(app.selected_handles(), [11, 22]);
    assert!(app.drag.is_none());
    draw(&app, size, 1., "combo-list");
    app.view
        .group
        .update(toggle_group::Event::Toggle(ViewMode::Layout));
    send(
        &mut app,
        &mut cache,
        point,
        &[iced::Event::Window(iced::window::Event::RedrawRequested(
            iced::time::Instant::now(),
        ))],
    );
    let card = crate::layout::layout_card_rect(&app.windows[0], &app.layout_geo().0);
    let inside = Point::new(card.left as f32 + 40., card.top as f32 + 80.);
    send(&mut app, &mut cache, inside, &ctrl);
    assert_eq!(app.selected_handles(), [22]);
    send(&mut app, &mut cache, inside, &ctrl);
    assert_eq!(app.selected_handles(), [11, 22]);
    assert!(app.drag.is_none());
    draw(&app, size, 1., "combo-layout");
    app.settings = Some(view::Section::ForegroundHotKey);
    app.hotkey_errors[0] = Some(std::io::Error::from_raw_os_error(1409));
    draw(&app, size, 1., "combo-conflict");
    app.hotkey_errors[0] = None;
    draw(&app, size, 1., "combo-conflict-cleared");
}

#[test]
#[ignore = "requires an isolated Windows desktop"]
fn desktop_combined_show_recalls_only_the_fixture_manager() {
    let (mut app, [manager, other]) = desktop_list();
    let untouched = win32::window_placement(other);
    app.manager_hwnd = manager;
    win32::apply_window_action(manager, WindowAction::Minimize).unwrap();
    assert_eq!(
        win32::window_placement(manager).unwrap().state,
        WindowState::Minimized
    );
    let _ = app.update(Message::GlobalHotKey(
        crate::global_hotkey::HotKeyEvent::Show,
    ));
    let recalled = win32::window_placement(manager).unwrap();
    println!(
        "Native recall through HotKeyEvent::Show: {recalled:?}; foreground={}",
        win32::is_foreground(manager)
    );
    assert_eq!(recalled.state, WindowState::Normal);
    assert_eq!(win32::window_placement(other), untouched);
    assert!(!crate::model::is_offscreen(&recalled.rect, &app.screens));
    destroy_fixture(manager);
    destroy_fixture(other);
}
