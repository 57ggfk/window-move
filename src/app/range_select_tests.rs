use super::*;
use crate::model::{Rect, WindowState};
use iced::advanced::clipboard;
use iced::advanced::layout::Limits;
use iced::advanced::widget::operation::Outcome;
use iced::advanced::widget::{Operation, Tree};
use iced::advanced::Layout;
use iced::keyboard::{key::Named, Key, Modifiers};
use iced::mouse;
use iced::{Point, Size};
use iced_runtime::user_interface::Cache;
use iced_runtime::{task as runtime_task, Action, UserInterface};

fn window(hwnd: usize, screen: usize, title: &str) -> WindowInfo {
    WindowInfo {
        hwnd,
        pid: 1,
        title: title.into(),
        program: "fixture.exe".into(),
        screen,
        rect: Rect {
            left: 0,
            top: 0,
            right: 400,
            bottom: 300,
        },
        state: WindowState::Normal,
        topmost: false,
    }
}

fn range_app() -> App {
    App {
        windows: vec![
            window(11, 0, "Alpha"),
            window(22, 0, "Alpine"),
            window(33, 1, "Gamma"),
            window(44, 1, "Delta"),
            window(55, 2, "Epsilon"),
        ],
        ..App::default()
    }
}

fn screen(index: usize) -> Screen {
    Screen {
        monitor: index + 1,
        rect: Rect {
            left: 1920 * index as i32,
            top: 0,
            right: 1920 * (index as i32 + 1),
            bottom: 1080,
        },
        primary: index == 0,
        work_rect: None,
        dpi: 96,
    }
}

fn key_event(key: Key, modifiers: Modifiers) -> iced::Event {
    iced::Event::Keyboard(iced::keyboard::Event::KeyPressed {
        key: key.clone(),
        modified_key: key,
        physical_key: iced::keyboard::key::Physical::Unidentified(
            iced::keyboard::key::NativeCode::Unidentified,
        ),
        location: iced::keyboard::Location::Standard,
        modifiers,
        text: None,
        repeat: false,
    })
}

fn send_events(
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
    for message in messages.iter().cloned() {
        let _ = match message {
            Message::Shortcut(key) => app.handle_shortcut(key, true),
            other => app.update(other),
        };
    }
    messages
}

fn apply_widget_task(app: &mut App, task: iced::Task<Message>, cache: &mut Cache) {
    use iced::futures::{executor::block_on, StreamExt};
    if let Some(mut stream) = runtime_task::into_stream(task) {
        while let Some(Action::Widget(mut operation)) = block_on(stream.next()) {
            let mut renderer = iced::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.));
            let mut ui = UserInterface::build(
                app.view(),
                Size::new(1080., 440.),
                std::mem::take(cache),
                &mut renderer,
            );
            loop {
                ui.operate(&renderer, operation.as_mut());
                let Outcome::Chain(next) = operation.finish() else {
                    break;
                };
                operation = next;
            }
            *cache = ui.into_cache();
        }
    }
}

fn reveal_visible(app: &App, hwnd: usize, cache: &mut Cache) -> bool {
    let mut renderer = iced::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.));
    let mut ui = UserInterface::build(
        app.view(),
        Size::new(1080., 440.),
        std::mem::take(cache),
        &mut renderer,
    );
    let mut reveal = shortcuts::Reveal::new(hwnd);
    ui.operate(&renderer, &mut reveal);
    *cache = ui.into_cache();
    reveal.is_visible()
}

fn visible_rows(app: &App) -> Vec<usize> {
    app.window_groups()
        .into_iter()
        .flat_map(|(_, windows)| windows)
        .map(|win| win.hwnd)
        .collect()
}

#[test]
fn shift_click_expands_contracts_and_reverses_from_anchor() {
    let mut app = range_app();
    let _ = app.select_with_modifiers(22, false, false);
    let _ = app.select_with_modifiers(44, true, false);
    assert_eq!(app.selected_handles(), vec![22, 33, 44]);
    assert_eq!(app.selected, Some(44));
    assert_eq!(app.range_anchor(), Some(22));

    let _ = app.select_with_modifiers(33, true, false);
    assert_eq!(app.selected_handles(), vec![22, 33]);
    assert_eq!(app.selected, Some(33));

    let _ = app.select_with_modifiers(11, true, false);
    assert_eq!(app.selected_handles(), vec![11, 22]);
    assert_eq!(app.range_anchor(), Some(22));

    let _ = app.select_with_modifiers(11, true, false);
    assert_eq!(app.selected_handles(), vec![11, 22]);
    let _ = app.select_with_modifiers(22, true, false);
    assert_eq!(app.selected_handles(), vec![22]);
    let _ = app.select_with_modifiers(55, true, false);
    assert_eq!(app.selected_handles(), vec![22, 33, 44, 55]);
}

#[test]
fn ctrl_shift_click_adds_and_shrinks_range_over_existing_selection() {
    let mut app = range_app();
    let _ = app.select_with_modifiers(11, false, true);
    let _ = app.select_with_modifiers(44, true, true);
    assert_eq!(app.selected_handles(), vec![11, 22, 33, 44]);
    let _ = app.select_with_modifiers(33, true, true);
    assert_eq!(app.selected_handles(), vec![11, 22, 33]);
    let _ = app.select_with_modifiers(11, true, true);
    assert_eq!(app.selected_handles(), vec![11]);
    let _ = app.select_with_modifiers(55, true, true);
    assert_eq!(app.selected_handles(), vec![11, 22, 33, 44, 55]);

    let mut app = range_app();
    let _ = app.select_with_modifiers(11, false, true);
    let _ = app.select_with_modifiers(55, false, true);
    assert_eq!(app.selected_handles(), vec![11, 55]);
    let _ = app.select_with_modifiers(33, true, true);
    assert_eq!(app.selected_handles(), vec![11, 33, 44, 55]);
    let _ = app.select_with_modifiers(33, true, false);
    assert_eq!(app.selected_handles(), vec![33, 44, 55]);
}

#[test]
fn shift_arrows_follow_filtered_order_and_ctrl_adds_range() {
    let mut app = range_app();
    let _ = app.select_with_modifiers(22, false, false);
    let _ = app.extend_selection(true, false);
    assert_eq!(app.selected_handles(), vec![22, 33]);
    let _ = app.extend_selection(true, false);
    assert_eq!(app.selected_handles(), vec![22, 33, 44]);
    let _ = app.extend_selection(true, false);
    assert_eq!(app.selected_handles(), vec![22, 33, 44, 55]);
    let _ = app.extend_selection(true, false);
    assert_eq!(app.selected_handles(), vec![22, 33, 44, 55]);
    assert_eq!(app.selected, Some(55));
    let _ = app.extend_selection(false, false);
    assert_eq!(app.selected_handles(), vec![22, 33, 44]);
    let _ = app.extend_selection(false, false);
    assert_eq!(app.selected_handles(), vec![22, 33]);
    let _ = app.extend_selection(false, false);
    assert_eq!(app.selected_handles(), vec![22]);
    let _ = app.extend_selection(false, false);
    assert_eq!(app.selected_handles(), vec![11, 22]);
    let _ = app.extend_selection(false, false);
    assert_eq!(app.selected_handles(), vec![11, 22]);

    let _ = app.update(Message::Query("a".into()));
    let _ = app.select_with_modifiers(11, false, false);
    let _ = app.extend_selection(true, false);
    let _ = app.extend_selection(true, false);
    assert_eq!(app.selected_handles(), vec![11, 22, 33]);
    assert!(!app.selected_handles().contains(&55));

    let mut app = range_app();
    let _ = app.select_with_modifiers(11, false, true);
    let _ = app.select_with_modifiers(55, false, true);
    let _ = app.extend_selection(false, true);
    assert_eq!(app.selected_handles(), vec![11, 44, 55]);
    let _ = app.extend_selection(false, true);
    assert_eq!(app.selected_handles(), vec![11, 33, 44, 55]);
    let _ = app.extend_selection(true, true);
    assert_eq!(app.selected_handles(), vec![11, 44, 55]);
}

#[test]
fn shift_range_follows_visible_screen_group_order() {
    let mut app = App {
        windows: vec![
            window(11, 1, "One"),
            window(22, 0, "Two"),
            window(33, 1, "Three"),
            window(44, 0, "Four"),
        ],
        ..App::default()
    };
    assert_eq!(visible_rows(&app), vec![11, 33, 22, 44]);
    let _ = app.select_with_modifiers(11, false, false);
    let _ = app.select_with_modifiers(44, true, false);
    assert_eq!(app.selected_handles(), vec![11, 22, 33, 44]);
    let _ = app.select_with_modifiers(33, true, false);
    assert_eq!(app.selected_handles(), vec![11, 33]);
}

#[test]
fn anchor_invalidation_and_search_filter_fall_back_safely() {
    let mut app = range_app();
    let _ = app.select_with_modifiers(22, false, false);
    let _ = app.sync_window(22, None);
    assert!(app.selected_handles().is_empty());
    let _ = app.extend_selection(true, false);
    assert_eq!(app.selected_handles(), vec![11]);
    assert_eq!(app.range_anchor(), Some(11));
    let _ = app.extend_selection(true, false);
    assert_eq!(app.selected_handles(), vec![11, 33]);

    let mut app = range_app();
    let _ = app.select_with_modifiers(11, false, false);
    let _ = app.select_with_modifiers(44, false, true);
    assert_eq!(app.selected_handles(), vec![11, 44]);
    let _ = app.update(Message::Query("Al".into()));
    assert_eq!(app.selected_handles(), vec![11, 44]);
    assert_eq!(app.range_anchor(), None);
    let _ = app.select_with_modifiers(22, true, false);
    assert_eq!(app.selected_handles(), vec![11, 22]);
    assert_eq!(app.range_anchor(), Some(11));

    let mut app = range_app();
    let _ = app.select_with_modifiers(11, false, false);
    let _ = app.select_with_modifiers(44, true, false);
    let _ = app.update(Message::Query("Al".into()));
    assert_eq!(app.selected_handles(), vec![11, 22, 33, 44]);
    let _ = app.extend_selection(true, false);
    assert_eq!(app.selected_handles(), vec![11, 22]);
}

#[test]
fn shift_arrows_scroll_the_new_endpoint_into_view() {
    let mut app = App {
        windows: (0..14)
            .map(|index| window(100 + index, 0, &format!("Window {index}")))
            .collect(),
        ..App::default()
    };
    app.layout_viewport = Size::new(1080., 440.);
    let _ = app.select_with_modifiers(100, false, false);
    let mut cache = Cache::default();
    let mut target = 100;
    for _ in 0..9 {
        let task = app.handle_shortcut(shortcuts::Shortcut::ExtendNext, true);
        apply_widget_task(&mut app, task, &mut cache);
        target = app.selected.unwrap();
    }
    assert_eq!(target, 109);
    assert!(
        reveal_visible(&app, target, &mut cache),
        "Shift+Down must reveal the extended row"
    );
}

#[test]
fn shift_click_routes_modifiers_from_the_same_event_batch() {
    let mut app = App {
        windows: vec![
            window(11, 0, "Fixture 11"),
            window(22, 0, "Fixture 22"),
            window(33, 0, "Fixture 33"),
        ],
        screens: vec![screen(0)],
        ..App::default()
    };
    app.layout_viewport = Size::new(1080., 760.);
    let _ = app.select_with_modifiers(11, false, false);
    let mut cache = Cache::default();
    let point = Point::new(130., 280.);
    let events = [
        iced::Event::Keyboard(iced::keyboard::Event::ModifiersChanged(Modifiers::SHIFT)),
        iced::Event::Mouse(mouse::Event::CursorMoved { position: point }),
        iced::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
        iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
        iced::Event::Keyboard(iced::keyboard::Event::ModifiersChanged(Modifiers::empty())),
    ];
    let messages = send_events(&mut app, &mut cache, point, &events);
    assert_eq!(app.selected_handles(), vec![11, 22, 33], "{messages:?}");
    assert!(!app.shift_pressed);
    assert!(app.drag.is_none());
    let _ = send_events(
        &mut app,
        &mut cache,
        Point::new(130., 120.),
        &[
            iced::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
            iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
        ],
    );
    assert_eq!(app.selected_handles(), vec![11]);
}

#[test]
fn dragging_a_selected_row_keeps_the_multi_selection_and_previews_every_selected_window() {
    let mut app = range_app();
    app.screens = vec![screen(0), screen(1), screen(2)];
    app.list_bounds = iced::Rectangle::with_size(Size::new(1080., 760.));
    let _ = app.select_with_modifiers(11, false, false);
    let _ = app.select_with_modifiers(22, false, true);
    assert_eq!(app.selected_handles(), vec![11, 22]);
    let _ = app.update(Message::ListDragStart(11, 100., 100.));
    assert_eq!(app.selected_handles(), vec![11, 22]);
    let _ = app.update(Message::ListDragMove(140., 100.));
    let panel = app.list_drag_panel.clone().expect("screen picker");
    let card = panel
        .cards
        .iter()
        .find(|card| card.screen == 1)
        .expect("second screen card");
    let point = card.rect.center();
    let _ = app.update(Message::ListDragMove(point.x, point.y));
    let target = app.drag.as_ref().unwrap().list_target.unwrap();
    let _ = app.update(Message::ListDropTarget(target));
    let preview = app.batch_preview().expect("batch preview");
    assert_eq!(preview.kind, multi_select::BatchKind::Move);
    assert_eq!(preview.screen, 1);
    assert_eq!(
        preview
            .windows
            .iter()
            .map(|item| item.target.hwnd)
            .collect::<Vec<_>>(),
        vec![11, 22]
    );
    let _ = app.update(Message::CancelBatch);

    let _ = app.update(Message::ListDragStart(11, 100., 100.));
    let _ = app.update(Message::CardReleased(Point::new(100., 100.)));
    assert_eq!(app.selected_handles(), vec![11]);
}

#[test]
fn shift_shortcuts_are_routed_without_stealing_plain_arrows() {
    let down = Key::Named(Named::ArrowDown);
    assert_eq!(
        shortcuts::shortcut(&down, Modifiers::SHIFT, false, false),
        Some(shortcuts::Shortcut::ExtendNext)
    );
    assert_eq!(
        shortcuts::shortcut(&down, Modifiers::SHIFT, true, false),
        None
    );
    assert_eq!(
        shortcuts::shortcut(&down, Modifiers::CTRL | Modifiers::SHIFT, false, false),
        Some(shortcuts::Shortcut::ExtendNext)
    );
    assert_eq!(
        shortcuts::shortcut(&down, Modifiers::SHIFT | Modifiers::ALT, false, false),
        None
    );
    assert_eq!(
        shortcuts::shortcut(&down, Modifiers::empty(), false, false),
        Some(shortcuts::Shortcut::Next)
    );
    assert_eq!(
        key_event(down.clone(), Modifiers::SHIFT),
        iced::Event::Keyboard(iced::keyboard::Event::KeyPressed {
            key: down.clone(),
            modified_key: down,
            physical_key: iced::keyboard::key::Physical::Unidentified(
                iced::keyboard::key::NativeCode::Unidentified,
            ),
            location: iced::keyboard::Location::Standard,
            modifiers: Modifiers::SHIFT,
            text: None,
            repeat: false,
        })
    );
}

#[test]
fn reveal_operation_keeps_scroll_geometry_after_widget_build() {
    let app = App {
        windows: (0..10)
            .map(|index| window(100 + index, 0, &format!("Window {index}")))
            .collect(),
        ..App::default()
    };
    let renderer = iced::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.));
    let mut list = app.list_view();
    let mut tree = Tree::new(list.as_widget());
    let root = list.as_widget_mut().layout(
        &mut tree,
        &renderer,
        &Limits::new(Size::ZERO, Size::new(1080., 300.)),
    );
    let mut operate = |operation: &mut dyn Operation| {
        list.as_widget_mut()
            .operate(&mut tree, Layout::new(&root), &renderer, operation)
    };
    let mut reveal = shortcuts::Reveal::new(109);
    operate(&mut reveal);
    let Outcome::Chain(mut scroll) = Operation::<()>::finish(&reveal) else {
        panic!("row missing");
    };
    operate(scroll.as_mut());
    let mut check = shortcuts::Reveal::new(109);
    operate(&mut check);
    assert!(check.is_visible());
}
