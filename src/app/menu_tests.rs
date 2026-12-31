use super::commands::ACTIONS;
use super::*;
use crate::app::menu;
use crate::model::{Rect, WindowAction, WindowState};
use crate::win32::{self, enumerate_screens, enumerate_windows};
use iced::advanced::{clipboard, layout::Limits, mouse, widget::Tree, Layout, Shell};
use iced::mouse::{Button, Event::ButtonPressed};
use iced::Point;
use iced_cube::dropdown_menu;

mod arrange;
mod batch;
mod batch_desktop;
mod batch_select;
mod hidden;
mod ignore;
mod layout_menu;
mod movement;
mod rendering;

#[test]
fn offscreen_candidates_only_include_normal_non_intersecting_windows() {
    let mut app = sample();
    app.screens = vec![Screen {
        monitor: 1,
        rect: Rect {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        },
        primary: true,
        work_rect: None,
        dpi: 96,
    }];
    let offscreen = Rect {
        left: 2400,
        top: 100,
        right: 2800,
        bottom: 600,
    };
    app.windows = vec![
        WindowInfo {
            hwnd: 1,
            rect: offscreen,
            state: WindowState::Normal,
            ..app.windows[0].clone()
        },
        WindowInfo {
            hwnd: 2,
            rect: offscreen,
            state: WindowState::Minimized,
            ..app.windows[0].clone()
        },
        WindowInfo {
            hwnd: 3,
            rect: Rect {
                left: 1900,
                top: 100,
                right: 2400,
                bottom: 600,
            },
            state: WindowState::Normal,
            ..app.windows[0].clone()
        },
        WindowInfo {
            hwnd: 4,
            rect: Rect {
                left: 100,
                top: 100,
                right: 600,
                bottom: 600,
            },
            state: WindowState::Normal,
            ..app.windows[0].clone()
        },
    ];
    let candidates = app.offscreen_candidates();
    assert_eq!(candidates.len(), 1);
    assert_eq!(candidates[0].hwnd, 1);
}

fn sample() -> App {
    let rect = Rect {
        left: 0,
        top: 0,
        right: 960,
        bottom: 640,
    };
    let screens = (0..2)
        .map(|i| Screen {
            monitor: i + 1,
            rect,
            primary: i == 0,
            work_rect: None,
            dpi: 96,
        })
        .collect();
    let windows = [11, 22]
        .into_iter()
        .map(|hwnd| WindowInfo {
            hwnd,
            pid: 123,
            title: format!("Fixture {hwnd}"),
            program: "fixture".into(),
            screen: 0,
            rect,
            state: WindowState::Normal,
            topmost: false,
        })
        .collect();
    let mut app = App {
        screens,
        windows,
        ..App::default()
    };
    app.apply_choices(LanguageMode::SimplifiedChinese, ThemeMode::System);
    app
}

// Route events through the overlay first, as iced does on the desktop.
fn dispatch(app: &mut App, cursor: Point, event: iced::Event) -> bool {
    let mut tree = Tree::empty();
    dispatch_with_tree(app, &mut tree, cursor, event)
}

fn dispatch_with_tree(app: &mut App, tree: &mut Tree, cursor: Point, event: iced::Event) -> bool {
    let renderer = iced::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.0));
    let mut list = app.route_input(app.list_view());
    tree.diff(list.as_widget());
    let size = Size::new(800.0, 560.0);
    let root = list
        .as_widget_mut()
        .layout(tree, &renderer, &Limits::new(Size::ZERO, size));
    let mut messages = Vec::new();
    let mut shell = Shell::new(&mut messages);
    let cursor = mouse::Cursor::Available(cursor);
    let had_menu = if let Some(panel) = list.as_widget_mut().overlay(
        tree,
        Layout::new(&root),
        &renderer,
        &root.bounds(),
        iced::Vector::ZERO,
    ) {
        let mut panel = iced::advanced::overlay::Nested::new(panel);
        let layout = panel.layout(&renderer, size);
        panel.update(
            &event,
            Layout::new(&layout),
            cursor,
            &renderer,
            &mut clipboard::Null,
            &mut shell,
        );
        true
    } else {
        false
    };
    if !shell.is_event_captured() {
        list.as_widget_mut().update(
            tree,
            &event,
            Layout::new(&root),
            cursor,
            &renderer,
            &mut clipboard::Null,
            &mut shell,
            &root.bounds(),
        );
    }
    drop(list);
    for message in messages {
        let _ = match message {
            Message::Shortcut(key) => app.handle_shortcut(key, true),
            other => app.update(other),
        };
    }
    had_menu
}

fn press_row(app: &mut App, index: usize, button: Button) -> bool {
    let y = 60.0 + 88.0 * index as f32;
    dispatch(
        app,
        Point::new(400.0 - 200.0 * index as f32, y),
        iced::Event::Mouse(ButtonPressed(button)),
    )
}

fn long_list() -> App {
    let mut app = sample();
    for hwnd in 33..45 {
        app.windows.push(WindowInfo {
            hwnd,
            ..app.windows[0].clone()
        });
    }
    app
}

fn wheel(y: f32) -> iced::Event {
    iced::Event::Mouse(mouse::Event::WheelScrolled {
        delta: mouse::ScrollDelta::Pixels { x: 0.0, y },
    })
}

#[test]
fn scrolled_list_retargets_the_visible_row_and_rejects_a_reordered_choice() {
    let mut app = long_list();
    let mut tree = Tree::empty();
    let first = Point::new(400.0, 60.0);
    dispatch_with_tree(&mut app, &mut tree, first, wheel(-88.0));
    let click = iced::Event::Mouse(ButtonPressed(Button::Right));
    dispatch_with_tree(&mut app, &mut tree, first, click.clone());
    assert_eq!(app.selected, Some(22));
    assert!(dispatch_with_tree(
        &mut app,
        &mut tree,
        Point::new(120.0, 148.0),
        click
    ));
    assert_eq!(app.selected, Some(33));
    let stale = activate(&app, Command::Action(WindowAction::Maximize));
    app.windows.swap(1, 2);
    let _ = app.update(stale);
    assert!(!app.menu.state.is_open());
    assert_eq!(app.selected, Some(33));
    assert!(app.status.is_empty());
}

#[test]
fn scrolling_closes_the_screen_submenu_and_invalidates_its_commands() {
    use iced::keyboard::key::Named;
    let mut app = long_list();
    let mut tree = Tree::empty();
    let row = Point::new(400.0, 148.0);
    let outside = Point::new(100.0, 148.0);
    let right = iced::Event::Mouse(ButtonPressed(Button::Right));
    dispatch_with_tree(&mut app, &mut tree, row, right.clone());
    assert_eq!(app.selected, Some(22));
    key(&mut app, Named::ArrowDown);
    key(&mut app, Named::ArrowRight);
    let stale = activate(&app, Command::MoveToScreen(app.screens[0].target()));
    let generation = app.menu.generation;

    // Already at the top. An unchanged viewport must not dismiss the menu.
    dispatch_with_tree(&mut app, &mut tree, outside, wheel(88.0));
    assert_eq!(app.menu.state.menu().depth(), 2);
    assert_eq!(app.menu.generation, generation);
    dispatch_with_tree(&mut app, &mut tree, outside, wheel(-88.0));
    assert!(!app.menu.state.is_open());
    assert!(app.menu.state.target().is_none());
    assert_ne!(app.menu.generation, generation);
    let _ = app.update(stale.clone());
    assert_eq!(app.selected, Some(22));
    assert!(!dispatch_with_tree(&mut app, &mut tree, row, right));
    assert_eq!(app.selected, Some(33));
    let _ = app.update(stale);
    assert!(app.menu.state.is_open());
    assert!(app.status.is_empty());
}

#[test]
fn scrollbar_drag_invalidates_an_open_menu() {
    let mut app = long_list();
    let mut tree = Tree::empty();
    // Hold the thumb while opening the menu so outside dismissal cannot mask the scroll.
    let thumb = Point::new(795.0, 80.0);
    let left = iced::Event::Mouse(ButtonPressed(Button::Left));
    dispatch_with_tree(&mut app, &mut tree, thumb, left);
    let row = Point::new(400.0, 148.0);
    let right = iced::Event::Mouse(ButtonPressed(Button::Right));
    dispatch_with_tree(&mut app, &mut tree, row, right.clone());
    assert_eq!(app.selected, Some(22));
    let stale = activate(&app, Command::Action(WindowAction::Maximize));
    let position = Point::new(795.0, 119.0);
    let drag = iced::Event::Mouse(mouse::Event::CursorMoved { position });
    dispatch_with_tree(&mut app, &mut tree, position, drag);
    assert!(!app.menu.state.is_open());
    let release = iced::Event::Mouse(mouse::Event::ButtonReleased(Button::Left));
    dispatch_with_tree(&mut app, &mut tree, position, release);
    dispatch_with_tree(&mut app, &mut tree, row, right);
    assert_eq!(app.selected, Some(33));
    let _ = app.update(stale);
    assert!(app.menu.state.is_open());
    assert!(app.status.is_empty());
}

#[test]
fn right_click_retargets_the_open_list_menu_and_outside_click_dismisses_it() {
    let mut app = sample();
    assert!(!press_row(&mut app, 0, Button::Left));
    assert_eq!(app.selected, Some(11));
    assert!(!press_row(&mut app, 0, Button::Right));
    assert!(
        press_row(&mut app, 1, Button::Right),
        "missing context menu on A"
    );
    assert_eq!(app.selected, Some(22));
    let outside = Point::new(8.0, 500.0);
    let click = iced::Event::Mouse(ButtonPressed(Button::Left));
    assert!(
        dispatch(&mut app, outside, click.clone()),
        "missing context menu on B"
    );
    assert!(!dispatch(&mut app, outside, click));
    assert_eq!(app.selected, Some(22));
}

#[test]
fn template_menu_and_sidebar_share_all_localized_actions_in_both_scopes() {
    use crate::i18n::Language;
    use crate::templates::LayoutTemplate;
    use iced::keyboard::key::Named;

    for language in [Language::ZhCn, Language::ZhTw, Language::En] {
        for batch in [false, true] {
            let mut app = sample();
            app.language = language;
            if batch {
                app.select_window(11, false);
                app.select_window(22, true);
            }
            press_row(&mut app, 0, Button::Right);
            let arrange = if batch {
                "arrange_selected_windows"
            } else {
                "arrange_current_screen"
            };
            let tree = app.accessibility_tree();
            assert!(tree.find("window-move:toolbar:layout-templates").is_none());
            for (id, label) in [
                ("layout-templates", "layout_templates"),
                ("arrange", arrange),
            ] {
                let group = &tree.nodes[tree.find(&format!("window-move:menu:{id}")).unwrap()];
                assert_eq!(group.name, app.tr(label));
                assert_eq!(group.expanded, Some(false));
                assert!(group.children.is_empty());
            }
            key(&mut app, Named::End);
            key(&mut app, Named::ArrowUp);
            key(&mut app, Named::ArrowUp);
            key(&mut app, Named::ArrowUp);
            for (id, arrangement) in [("layout-templates", false), ("arrange", true)] {
                let parent = format!("window-move:menu:{id}");
                let tree = app.accessibility_tree();
                assert!(tree.nodes[tree.find(&parent).unwrap()].focused);
                key(&mut app, Named::ArrowRight);
                let tree = app.accessibility_tree();
                let group = &tree.nodes[tree.find(&parent).unwrap()];
                assert_eq!(group.expanded, Some(true));
                let templates: Vec<_> = LayoutTemplate::ALL
                    .into_iter()
                    .filter(|template| template.is_arrangement() == arrangement)
                    .collect();
                assert_eq!(group.children.len(), templates.len());
                for (&index, template) in group.children.iter().zip(templates) {
                    let node = &tree.nodes[index];
                    let label = template.label_key();
                    let action = tree
                        .find(&format!("window-move:action:template:{label}"))
                        .unwrap();
                    assert_eq!(node.name, app.tr(label));
                    assert_eq!(node.name, tree.nodes[action].name);
                    assert_eq!(node.automation_id, format!("window-move:menu:{label}"));
                }
                assert!(tree.nodes[group.children[0]].focused);
                key(&mut app, Named::Escape);
                key(&mut app, Named::ArrowDown);
            }
        }
    }
}

fn open_templates(app: &mut App) {
    let target = app.selected_window().unwrap().target();
    let _ = app.update(Message::Menu(
        app.menu.generation,
        context_menu::Event::Open(target, Point::new(90., 50.)),
    ));
    let _ = app.update(Message::Menu(
        app.menu.generation,
        context_menu::Event::Menu(dropdown_menu::Event::Activate(MenuItem::Templates)),
    ));
    assert_eq!(app.menu.state.menu().depth(), 2);
}

fn activate(app: &App, command: Command) -> Message {
    Message::Menu(
        app.menu.generation,
        context_menu::Event::Menu(dropdown_menu::Event::Activate(MenuItem::Command(command))),
    )
}

fn key(app: &mut App, named: iced::keyboard::key::Named) {
    assert!(press_key(app, named, false));
}

fn press_key(app: &mut App, named: iced::keyboard::key::Named, repeat: bool) -> bool {
    use iced::keyboard::{self, Key};
    let event = keyboard::Event::KeyPressed {
        key: Key::Named(named),
        modified_key: Key::Named(named),
        physical_key: keyboard::key::Physical::Unidentified(
            keyboard::key::NativeCode::Unidentified,
        ),
        location: keyboard::Location::Standard,
        modifiers: keyboard::Modifiers::empty(),
        text: None,
        repeat,
    };
    dispatch(app, Point::ORIGIN, iced::Event::Keyboard(event))
}

#[test]
fn escape_closes_one_menu_level_per_press_before_clearing_search() {
    use iced::keyboard::key::Named;
    let mut app = sample();
    app.query = "Fixture".into();
    press_row(&mut app, 1, Button::Right);
    key(&mut app, Named::ArrowDown);
    key(&mut app, Named::ArrowRight);
    assert_eq!(app.menu.state.menu().depth(), 2);
    key(&mut app, Named::Escape);
    assert_eq!(app.menu.state.menu().depth(), 1);
    assert_eq!(app.query, "Fixture");
    key(&mut app, Named::Escape);
    assert!(!app.menu.state.is_open());
    assert_eq!(app.query, "Fixture");
    assert_eq!(app.selected, Some(22));
    assert!(!press_key(&mut app, Named::Escape, false));
    assert!(app.query.is_empty());
}

#[test]
fn menu_blocks_repeats_and_ime_until_blur_discards_the_command() {
    use iced::advanced::input_method::Event as Ime;
    use iced::keyboard::key::Named;
    let mut app = sample();
    app.screens.clear();
    press_row(&mut app, 1, Button::Right);
    let stale = activate(&app, Command::Action(WindowAction::Activate));
    key(&mut app, Named::ArrowDown);
    for named in [Named::Enter, Named::Escape] {
        assert!(press_key(&mut app, named, true));
        assert!(app.menu.state.is_open());
    }
    for event in [
        Ime::Opened,
        Ime::Preedit(String::new(), None),
        Ime::Commit("拼".into()),
    ] {
        dispatch(&mut app, Point::ORIGIN, iced::Event::InputMethod(event));
        assert!(app.composing);
        key(&mut app, Named::Enter);
        assert!(app.menu.state.is_open());
    }
    dispatch(
        &mut app,
        Point::ORIGIN,
        iced::Event::Window(iced::window::Event::Unfocused),
    );
    assert!(!app.composing);
    assert!(!app.menu.state.is_open());
    press_row(&mut app, 0, Button::Right);
    let _ = app.update(stale);
    assert!(app.menu.state.is_open());
    assert_eq!(app.selected, Some(11));
    assert!(app.status.is_empty());
}

#[test]
fn queued_shortcuts_cannot_change_a_new_menu_target() {
    use shortcuts::Shortcut;
    let mut app = sample();
    app.query = "Fixture".into();
    press_row(&mut app, 1, Button::Right);
    for key in [
        Shortcut::Previous,
        Shortcut::Activate,
        Shortcut::Escape,
        Shortcut::Find,
    ] {
        assert_eq!(app.handle_shortcut(key, true).units(), 0);
        assert!(app.menu.state.is_open());
        assert_eq!(app.selected, Some(22));
        assert_eq!(app.query, "Fixture");
    }
}

#[test]
fn screen_submenu_tracks_snapshot_and_keyboard_cancel_rejects_late_choices() {
    use iced::keyboard::key::Named;
    let mut app = sample();
    let screens = app.screens.clone();
    for count in [2, 1, 0] {
        app.screens.truncate(count);
        press_row(&mut app, 0, Button::Right);
        let menu = app.menu.state.menu();
        for i in 0..2 {
            let item = menu.item(MenuItem::Command(Command::MoveToScreen(
                screens[i].target(),
            )));
            assert_eq!(item.is_some(), i < count);
            if let Some(item) = item {
                assert!(item.label.contains(&format!("屏幕 {}", i + 1)));
            }
        }
        for (label, command) in ACTIONS {
            assert_eq!(
                menu.item(MenuItem::Command(command)).unwrap().label,
                app.tr(label)
            );
        }
        if count > 0 {
            key(&mut app, Named::ArrowDown);
            key(&mut app, Named::ArrowRight);
            assert_eq!(app.menu.state.menu().depth(), 2);
            key(&mut app, Named::Escape);
            assert_eq!(app.menu.state.menu().depth(), 1);
        }
        let stale = activate(&app, Command::Action(WindowAction::Maximize));
        key(&mut app, Named::Escape);
        assert!(!app.menu.state.is_open());
        let _ = app.update(stale);
        assert!(app.status.is_empty());
    }
}

#[test]
fn changing_context_discards_stale_commands_even_after_reopening() {
    for change in [
        Message::Query("Fixture".into()),
        Message::ViewChanged(toggle_group::Event::Toggle(ViewMode::Layout)),
        Message::Refresh,
    ] {
        let mut app = sample();
        press_row(&mut app, 0, Button::Right);
        let stale = activate(&app, Command::MoveToScreen(app.screens[0].target()));
        let _ = app.update(change);
        assert!(!app.menu.state.is_open());
        let status = app.status.clone();
        let _ = app.update(stale);
        assert_eq!(app.status, status);
    }
    let mut app = sample();
    press_row(&mut app, 0, Button::Right);
    let stale = activate(&app, Command::Action(WindowAction::Minimize));
    for index in [1, 0] {
        press_row(&mut app, index, Button::Right);
        let _ = app.update(stale.clone());
        assert!(app.menu.state.is_open());
        assert!(app.status.is_empty());
    }
}

#[test]
fn disappearance_and_screen_regrouping_cancel_the_menu() {
    for placement in [
        None,
        Some(WindowPlacement {
            monitor: 2,
            rect: Rect::default(),
            state: WindowState::Normal,
            topmost: false,
        }),
    ] {
        let mut app = sample();
        press_row(&mut app, 0, Button::Right);
        let stale = activate(&app, Command::Action(WindowAction::Restore));
        let _ = app.sync_window(11, placement);
        assert!(!app.menu.state.is_open());
        if placement.is_none() {
            assert_eq!(app.selected, None);
            assert!(app.status.contains("失效"));
        }
        let status = app.status.clone();
        let _ = app.update(stale);
        assert_eq!(app.status, status);
    }
}

#[test]
fn changed_owner_and_missing_handle_fail_visibly() {
    let mut app = sample();
    app.windows[0].hwnd = 0;
    press_row(&mut app, 0, Button::Right);
    let _ = app.update(activate(&app, Command::Action(WindowAction::Maximize)));
    assert!(app.status.contains("失效"));
    assert!(!app.menu.state.is_open());
    let mut app = sample();
    press_row(&mut app, 1, Button::Right);
    let stale = activate(&app, Command::MoveToScreen(app.screens[0].target()));
    app.windows[1].pid += 1;
    let _ = app.update(stale);
    assert!(app.status.contains("失效"));
    assert_eq!(app.selected, None);
}

pub(super) fn destroy_fixture(hwnd: usize) {
    #[link(name = "user32")]
    extern "system" {
        fn DestroyWindow(hwnd: usize) -> i32;
    }
    assert_ne!(unsafe { DestroyWindow(hwnd) }, 0);
}

// Isolated desktop tests write real settings. Give each test its own
// LOCALAPPDATA directory under target so parallel runs cannot share files.
pub(super) struct IsolatedSettings {
    root: std::path::PathBuf,
    previous: Option<std::ffi::OsString>,
    file: std::path::PathBuf,
}

impl IsolatedSettings {
    pub(super) fn new() -> Self {
        let root = std::env::current_dir()
            .unwrap()
            .join("target")
            .join(format!(
                "desktop-test-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
        std::fs::create_dir_all(&root).unwrap();
        let previous = std::env::var_os("LOCALAPPDATA");
        std::env::set_var("LOCALAPPDATA", &root);
        assert_eq!(
            crate::settings::path(),
            root.join("Window Move").join("settings.txt")
        );
        assert!(!crate::settings::path().exists());
        let file = crate::settings::path();
        Self {
            root,
            previous,
            file,
        }
    }
}

impl Drop for IsolatedSettings {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(self.file.with_file_name("hidden_windows.txt"));
        let _ = std::fs::remove_file(&self.file);
        let _ = std::fs::remove_file(self.file.with_extension("txt.tmp"));
        let _ = std::fs::remove_dir(self.file.parent().unwrap());
        let _ = std::fs::remove_dir(&self.root);
        match &self.previous {
            Some(value) => std::env::set_var("LOCALAPPDATA", value),
            None => std::env::remove_var("LOCALAPPDATA"),
        }
    }
}

#[test]
#[ignore = "requires a private Windows desktop with disposable fixtures"]
fn desktop_template_moves_the_selected_window_and_undoes_it() {
    let (mut app, [first, second]) = desktop_list();
    app.selected = Some(second);
    let before = win32::window_placement(second).unwrap();
    let target = app.windows[1].target();
    let _ = app.update(Message::Run(
        target,
        Command::Template(crate::templates::LayoutTemplate::LeftHalf),
    ));
    let expected = crate::i18n::tr(app.language, "template_applied").replace(
        "{template}",
        crate::i18n::tr(
            app.language,
            crate::templates::LayoutTemplate::LeftHalf.label_key(),
        ),
    );
    assert_eq!(app.status, expected);
    let moved = win32::window_placement(second).unwrap();
    assert_ne!(moved.rect, before.rect);
    assert_eq!(
        win32::window_placement(first).unwrap().rect,
        app.windows[0].rect
    );
    let _ = app.update(Message::UndoMove);
    assert_eq!(win32::window_placement(second).unwrap(), before);
    destroy_fixture(second);
    destroy_fixture(first);
}

pub(super) fn desktop_list<const N: usize>() -> (App, [usize; N]) {
    #[link(name = "user32")]
    extern "system" {
        fn CreateWindowExW(
            ex_style: u32,
            class: *const u16,
            title: *const u16,
            style: u32,
            x: i32,
            y: i32,
            width: i32,
            height: i32,
            parent: usize,
            menu: usize,
            instance: usize,
            param: *mut std::ffi::c_void,
        ) -> usize;
    }
    let mut app = App {
        screens: enumerate_screens().unwrap(),
        ..App::default()
    };
    app.apply_choices(LanguageMode::SimplifiedChinese, ThemeMode::System);
    let expected = crate::settings::load().ignore_rules.join(";");
    assert_eq!(
        app.ignore_rules,
        parse_rules(&expected),
        "desktop fixture must run with an isolated LOCALAPPDATA"
    );
    let owned: Vec<_> = win32::enumerate_windows(0, &app.screens)
        .into_iter()
        .filter(|win| win.pid == std::process::id())
        .map(|win| win.hwnd)
        .collect();
    assert!(
        owned.is_empty(),
        "leaked fixture windows before test: {owned:?}"
    );
    let before = win32::enumerate_windows(0, &app.screens)
        .into_iter()
        .filter(|win| win.pid == std::process::id())
        .count();
    let handles = std::array::from_fn(|index| {
        let class: Vec<_> = "STATIC\0".encode_utf16().collect();
        let title: Vec<_> = format!("MenuFixture{index}\0").encode_utf16().collect();
        let hwnd = unsafe {
            CreateWindowExW(
                0,
                class.as_ptr(),
                title.as_ptr(),
                0x10cf0000,
                64,
                64,
                480,
                320,
                0,
                0,
                0,
                std::ptr::null_mut(),
            )
        };
        assert_ne!(hwnd, 0);
        let win = enumerate_windows(0, &app.screens)
            .into_iter()
            .find(|w| w.hwnd == hwnd)
            .unwrap();
        assert_eq!(win.pid, std::process::id());
        app.windows.push(win);
        hwnd
    });
    let after = win32::enumerate_windows(0, &app.screens)
        .into_iter()
        .filter(|win| win.pid == std::process::id())
        .count();
    assert_eq!(
        after - handles.len(),
        before,
        "leaked fixture window before test"
    );
    (app, handles)
}

#[test]
#[ignore = "requires an interactive Windows desktop"]
fn desktop_scroll_rejects_old_commands_and_retargets_the_visible_row() {
    let (mut app, handles) = desktop_list::<14>();
    let [a, b, c, ..] = handles;
    let mut tree = Tree::empty();
    let left = iced::Event::Mouse(ButtonPressed(Button::Left));
    let right = iced::Event::Mouse(ButtonPressed(Button::Right));
    let row = Point::new(400.0, 148.0);
    let maximize = Point::new(440.0, 264.0);
    let placements = || handles.map(|hwnd| win32::window_placement(hwnd).unwrap());
    let before = placements();
    dispatch_with_tree(&mut app, &mut tree, Point::new(100.0, 60.0), left.clone());
    assert_eq!(app.selected, Some(a));
    dispatch_with_tree(&mut app, &mut tree, row, right.clone());
    assert_eq!(app.selected, Some(b));
    let stale = activate(&app, Command::Action(WindowAction::Maximize));
    dispatch_with_tree(&mut app, &mut tree, Point::new(100.0, 148.0), wheel(-88.0));
    let _ = app.update(stale.clone());
    assert_eq!(placements(), before);

    // Try both the translated and original positions of the old Maximize item.
    for point in [Point::new(440.0, 176.0), maximize] {
        let had_menu = dispatch_with_tree(&mut app, &mut tree, point, left.clone());
        assert!(!had_menu);
        assert_eq!(placements(), before);
    }
    dispatch_with_tree(&mut app, &mut tree, row, right);
    assert_eq!(app.selected, Some(c));
    let _ = app.update(stale);
    assert_eq!(placements(), before);
    assert!(dispatch_with_tree(&mut app, &mut tree, maximize, left));
    let after = placements();
    assert_eq!(after[2].state, WindowState::Maximized);
    assert_eq!(after[..2], before[..2]);
    assert_eq!(after[3..], before[3..]);
    for hwnd in handles {
        destroy_fixture(hwnd);
    }
}

#[test]
#[ignore = "requires an interactive Windows desktop"]
fn desktop_menu_targets_only_the_second_fixture() {
    let (mut app, [a, b]) = desktop_list();
    let before = win32::window_placement(a).unwrap();
    press_row(&mut app, 0, Button::Right);
    let old = activate(&app, Command::Action(WindowAction::Maximize));
    press_row(&mut app, 1, Button::Right);
    let _ = app.update(old);
    assert_eq!(win32::window_placement(b).unwrap(), before);
    assert_eq!(app.selected, Some(b));
    use iced::keyboard::key::Named;
    key(&mut app, Named::ArrowDown);
    key(&mut app, Named::ArrowRight);
    let destination = app
        .screens
        .iter()
        .position(|s| s.monitor != before.monitor)
        .unwrap_or(0);
    for _ in 0..destination {
        key(&mut app, Named::ArrowDown);
    }
    key(&mut app, Named::Enter);
    let moved = win32::window_placement(b).unwrap();
    assert_ne!(moved.rect, before.rect);
    assert_eq!(moved.monitor, app.screens[destination].monitor);
    assert_eq!(win32::window_placement(a).unwrap(), before);
    // The panel starts at the click point with a 4 px inset and 32 px rows.
    for (row, expected) in [(3, WindowState::Maximized), (5, WindowState::Normal)] {
        press_row(&mut app, 1, Button::Right);
        let point = Point::new(240.0, 148.0 + 20.0 + row as f32 * 32.0);
        assert!(dispatch(
            &mut app,
            point,
            iced::Event::Mouse(ButtonPressed(Button::Left))
        ));
        assert!(!app.menu.state.is_open());
        assert_eq!(win32::window_placement(b).unwrap().state, expected);
        assert_eq!(win32::window_placement(a).unwrap(), before);
    }
    let restored = win32::window_placement(b).unwrap();
    println!(
        "screens={:?}, initial={before:?}, moved={moved:?}, restored={restored:?}",
        app.screens
    );
    press_row(&mut app, 1, Button::Right);
    app.windows[1].pid += 1;
    let wrong_owner = app.windows[1].target();
    let _ = app.update(Message::Run(
        wrong_owner,
        Command::Action(WindowAction::Maximize),
    ));
    assert!(app.status.contains("失效"));
    assert_eq!(win32::window_placement(b).unwrap(), restored);
    app.windows[1].pid = std::process::id();
    press_row(&mut app, 1, Button::Right);
    destroy_fixture(b);
    let _ = app.update(activate(&app, Command::Action(WindowAction::Maximize)));
    assert!(app.status.contains("失效"));
    assert_eq!(win32::window_placement(a).unwrap(), before);
    destroy_fixture(a);
}
