use super::*;
use iced::Point;

// These tests exercise real settings persistence. Isolate the child process
// instead of changing LOCALAPPDATA underneath other Rust test threads.
pub(super) fn with_temp_preferences(test: impl FnOnce()) {
    let thread = std::thread::current();
    let name = thread.name().unwrap();
    if std::env::var("WM_VIEW_TEST_CHILD").as_deref() == Ok(name) {
        assert!(
            crate::settings::path().starts_with(std::env::current_dir().unwrap().join("target"))
        );
        test();
        return;
    }
    let root = std::env::current_dir()
        .unwrap()
        .join("target")
        .join(format!(
            "view-test-{}-{:?}",
            std::process::id(),
            thread.id()
        ));
    std::fs::create_dir(&root).unwrap();
    let status = std::process::Command::new(std::env::current_exe().unwrap())
        .env("LOCALAPPDATA", &root)
        .env("WM_VIEW_TEST_CHILD", name)
        .args(["--exact", name])
        .status()
        .unwrap();
    assert!(status.success());
    let file = root.join("Window Move/settings.txt");
    std::fs::remove_file(&file).unwrap();
    std::fs::remove_dir(file.parent().unwrap()).unwrap();
    std::fs::remove_dir(root).unwrap();
}

#[test]
fn startup_selects_exactly_one_view() {
    for (args, expected) in [
        (vec![], ViewMode::List),
        (vec!["gui".into()], ViewMode::List),
        (vec!["layout".into()], ViewMode::Layout),
        (vec!["gui".into(), "layout".into()], ViewMode::Layout),
    ] {
        let app = App::new(&args);
        assert_eq!(app.view.group.selected(), [expected]);
        assert_eq!(app.view.mode(), expected);
    }
}

#[test]
fn switching_preserves_search_and_selection_and_skips_repeated_previews() {
    let mut app = App {
        layout_viewport: Size::new(840.0, 600.0),
        ..App::default()
    };
    let _ = app.update(Message::Query("测试窗口".into()));
    app.selected = Some(42);

    for (mode, generation) in [
        (ViewMode::List, 0),
        (ViewMode::Layout, 1),
        (ViewMode::Layout, 1),
        (ViewMode::List, 1),
        (ViewMode::List, 1),
        (ViewMode::Layout, 2),
    ] {
        let _ = app.update(Message::ViewChanged(toggle_group::Event::Toggle(mode)));
        assert_eq!(app.view.group.selected(), [mode]);
        assert_eq!(app.view.mode(), mode);
        assert_eq!(app.previews.generation, generation);
        assert_eq!(app.query, "测试窗口");
        assert_eq!(app.selected, Some(42));
    }
}

#[test]
fn toolbar_clicks_switch_views_and_only_offer_the_active_tool() {
    with_temp_preferences(toolbar_clicks);
}

fn toolbar_clicks() {
    use iced::advanced::{clipboard, layout::Limits, mouse, widget::Tree, Layout, Shell};

    let mut app = App::default();
    let renderer = iced::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.0));
    let click = |app: &mut App, item: usize, fraction: f32| {
        let mut toolbar = app.toolbar();
        let mut tree = Tree::new(toolbar.as_widget());
        let limits = Limits::new(Size::ZERO, Size::new(464.0, 300.0));
        let root = toolbar
            .as_widget_mut()
            .layout(&mut tree, &renderer, &limits);
        let bounds = root.children()[item].bounds();
        let cursor = mouse::Cursor::Available(Point::new(
            bounds.x + bounds.width * fraction,
            bounds.center_y(),
        ));
        let mut messages = Vec::new();
        for event in [
            mouse::Event::ButtonPressed(mouse::Button::Left),
            mouse::Event::ButtonReleased(mouse::Button::Left),
        ] {
            toolbar.as_widget_mut().update(
                &mut tree,
                &iced::Event::Mouse(event),
                Layout::new(&root),
                cursor,
                &renderer,
                &mut clipboard::Null,
                &mut Shell::new(&mut messages),
                &root.bounds(),
            );
        }
        drop(toolbar);
        assert_eq!(messages.len(), 1);
        let _ = app.update(messages.pop().unwrap());
    };

    click(&mut app, 1, 0.5);
    assert_eq!(app.thumb, ThumbnailMode::Small);
    click(&mut app, 0, 0.75);
    assert_eq!(app.view.mode(), ViewMode::Layout);
    click(&mut app, 1, 0.5);
    assert_eq!(app.direction, LayoutDirection::Portrait);
    click(&mut app, 0, 0.25);
    assert_eq!(app.view.mode(), ViewMode::List);
    assert_eq!(app.thumb, ThumbnailMode::Small);
    let saved = crate::settings::load();
    assert_eq!(saved.thumb, crate::settings::ThumbnailMode::Small);
    assert_eq!(saved.direction, LayoutDirection::Portrait);
}

#[test]
fn narrow_toolbar_wraps_above_content_and_reserves_the_sidebar() {
    use iced::advanced::{layout::Limits, widget::Tree};

    let renderer = iced::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.0));
    for args in [vec![], vec!["layout".into()]] {
        let app = App::new(&args);
        let mut element = app.view();
        let mut tree = Tree::new(element.as_widget());
        for width in [480.0, 600.0, 1080.0] {
            let limits = Limits::new(Size::ZERO, Size::new(width, 320.0));
            let root = element
                .as_widget_mut()
                .layout(&mut tree, &renderer, &limits);
            let toolbar = &root.children()[0];
            let content = &root.children()[1];
            assert_eq!(toolbar.children().len(), 6);
            let first = toolbar.children()[0].bounds();
            let last = toolbar.children().last().unwrap().bounds();
            if width == 480.0 {
                assert!(last.y >= first.y + first.height);
            } else if width == 1080.0 {
                assert!(last.y < first.y + first.height);
            }
            assert!(toolbar.bounds().y + toolbar.size().height <= content.bounds().y);
            for item in toolbar.children() {
                assert!(item.bounds().x + item.size().width <= toolbar.size().width);
                assert!(item.bounds().y + item.size().height <= toolbar.size().height);
            }
            let main = content.children()[0].bounds();
            let sidebar = content.children()[1].bounds();
            assert_eq!(sidebar.width, 220.0);
            assert!(main.width > 0.0 && main.x + main.width <= sidebar.x);
            assert!(sidebar.x + sidebar.width <= content.size().width);
        }
    }
}
