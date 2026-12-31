use super::*;
use crate::settings::{LanguageMode, ThemeMode};
use iced::keyboard::{key::Named, Key, Modifiers};

fn key(named: Named) -> iced::Event {
    super::super::batch::press(Key::Named(named), Modifiers::empty(), None)
}

#[test]
fn keyboard_selects_appearance_without_activating_windows() {
    use iced::advanced::widget::operation::focusable;
    let mut app = fixture(LanguageMode::SimplifiedChinese, ThemeMode::System);
    app.settings = Some(view::Section::ForegroundHotKey);
    let size = Size::new(480., 320.);
    let mut renderer = iced::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.));
    let mut ui = UserInterface::build(app.view(), size, Cache::default(), &mut renderer);
    ui.operate(&renderer, &mut focusable::focus("toggle-enabled".into()));
    let back = super::super::batch::press(Key::Named(Named::Tab), Modifiers::SHIFT, None);
    let mut messages = Vec::new();
    let mut send = |events: &[iced::Event]| {
        let _ = ui.update(
            events,
            mouse::Cursor::Unavailable,
            &mut renderer,
            &mut clipboard::Null,
            &mut messages,
        );
        std::mem::take(&mut messages)
    };
    let theme = send(&[back.clone(), key(Named::ArrowRight)]);
    assert!(
        matches!(
            theme.as_slice(),
            [Message::ThemeChanged(toggle_group::Event::Next)]
        ),
        "{theme:?}"
    );
    assert!(send(&[back, key(Named::Enter)]).is_empty());
    assert!(send(&[key(Named::ArrowDown)]).is_empty());
    let selection = send(&[key(Named::Enter)]);
    assert!(
        matches!(
            selection.as_slice(),
            [Message::LanguageSelected(LanguageMode::TraditionalChinese)]
        ),
        "{selection:?}"
    );
    assert!(send(&[key(Named::Enter)]).is_empty());
    assert!(send(&[key(Named::Escape)]).is_empty());
    let theme = send(&[key(Named::Tab), key(Named::End)]);
    assert!(
        matches!(
            theme.as_slice(),
            [Message::ThemeChanged(toggle_group::Event::Last)]
        ),
        "{theme:?}"
    );
}

fn fixture(mode: LanguageMode, theme: ThemeMode) -> App {
    let mut app = scenario();
    app.apply_choices(mode, theme);
    let win = &mut app.windows[0];
    win.title = "Quarterly report".into();
    win.program = "editor.exe".into();
    win.rect = Rect {
        left: 0,
        top: 0,
        right: 1256,
        bottom: 1038,
    };
    app.windows[1].state = WindowState::Maximized;
    app
}

fn click_at(app: &App, size: Size, cache: &mut Cache, x: f32, y: f32) -> Vec<Message> {
    let mut renderer = iced::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.));
    let mut ui = UserInterface::build(app.view(), size, std::mem::take(cache), &mut renderer);
    let position = Point::new(x, y);
    let mut messages = Vec::new();
    let _ = ui.update(
        &[
            iced::Event::Mouse(mouse::Event::CursorMoved { position }),
            iced::Event::Mouse(ButtonPressed(Button::Left)),
            iced::Event::Mouse(mouse::Event::ButtonReleased(Button::Left)),
        ],
        mouse::Cursor::Available(position),
        &mut renderer,
        &mut clipboard::Null,
        &mut messages,
    );
    *cache = ui.into_cache();
    messages
}

#[test]
fn drag_thumbnail_switch_accepts_clicks_in_each_language() {
    let size = Size::new(960., 600.);
    for (mode, language, y) in [
        (LanguageMode::SimplifiedChinese, "cn", 374.),
        (LanguageMode::TraditionalChinese, "tw", 374.),
        (LanguageMode::English, "en", 342.),
    ] {
        let mut app = fixture(mode, ThemeMode::Light);
        app.settings = Some(view::Section::ForegroundHotKey);
        app.glass_blur = win32::GLASS_BLUR_DEFAULT;
        let mut renderer = iced::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.));
        for show in [false, true] {
            app.show_cross_screen_drag_thumbnail = show;
            let mut ui = UserInterface::build(app.view(), size, Cache::default(), &mut renderer);
            let _ = ui.update(
                &[wheel(-3000.)],
                mouse::Cursor::Available(Point::new(840., 300.)),
                &mut renderer,
                &mut clipboard::Null,
                &mut Vec::new(),
            );
            let mut cache = ui.into_cache();
            let messages = click_at(&app, size, &mut cache, 765., y);
            assert!(
                matches!(messages.as_slice(), [Message::ToggleDragThumbnail]),
                "{language}: show={show}, {messages:?}"
            );
            if std::env::var_os("WM_UI_SHOTS").is_some() {
                let name = format!("drag-thumbnail-{language}-show-{show}");
                draw_with_cache(&app, size, 1., &name, cache);
            }
        }
    }
}

#[test]
fn narrow_settings_offer_direct_theme_and_language_selection() {
    let size = Size::new(480., 320.);
    for mode in [
        LanguageMode::SimplifiedChinese,
        LanguageMode::TraditionalChinese,
        LanguageMode::English,
    ] {
        let mut app = fixture(mode, ThemeMode::System);
        app.settings = Some(view::Section::ForegroundHotKey);
        let mut cache = Cache::default();
        for (x, expected) in [
            (412., ThemeMode::Dark),
            (284., ThemeMode::System),
            (355., ThemeMode::Light),
        ] {
            let messages = click_at(&app, size, &mut cache, x, 239.);
            assert!(
                matches!(messages.as_slice(), [Message::ThemeChanged(toggle_group::Event::Toggle(selected))] if *selected == expected),
                "{mode:?}: {messages:?}"
            );
        }
        for (y, expected) in [
            (40., LanguageMode::System),
            (72., LanguageMode::SimplifiedChinese),
            (104., LanguageMode::TraditionalChinese),
            (136., LanguageMode::English),
        ] {
            assert!(click_at(&app, size, &mut cache, 341., 178.).is_empty());
            let selected = click_at(&app, size, &mut cache, 341., y);
            assert!(
                matches!(selected.as_slice(), [Message::LanguageSelected(value)] if *value == expected),
                "{mode:?} at {y}: {selected:?}"
            );
        }
    }
}

#[test]
#[ignore = "requires a private desktop and a fresh LOCALAPPDATA under target"]
fn choice_persistence_and_menu_invalidation() {
    let _settings = crate::app::menu_tests::IsolatedSettings::new();
    use crate::settings::{self, Settings};
    assert!(settings::path().starts_with(std::env::current_dir().unwrap().join("target")));
    assert!(!settings::path().exists());
    let legacy = "theme=dark\nlanguage=zh-tw\ntoggle=off\nexclude_rules=program:editor.exe\nthumb_mode=compact\nprivacy_mode=true\n";
    std::fs::create_dir_all(settings::path().parent().unwrap()).unwrap();
    std::fs::write(settings::path(), legacy).unwrap();
    let initial = Settings::parse(legacy);
    let mut app = App::new(&["layout".into()]);
    assert_eq!(app.view.theme(), ThemeMode::Dark);
    assert_eq!(app.configured, [None, initial.move_foreground, None]);
    assert_eq!(app.hotkey_disabled, [false, false, false]);
    assert_eq!(app.language, Language::ZhTw);
    assert_eq!(app.privacy_mode, PrivacyMode::Hidden);
    assert_eq!(app.preview_source(), preview::Source::Hidden);
    let data = scenario();
    app.screens = data.screens;
    app.windows = data.windows;
    app.selected = Some(11);
    for (language, theme) in [
        (LanguageMode::English, ThemeMode::Light),
        (LanguageMode::System, ThemeMode::Dark),
        (LanguageMode::TraditionalChinese, ThemeMode::System),
        (LanguageMode::SimplifiedChinese, ThemeMode::Dark),
    ] {
        let target = app.windows[0].target();
        let open = |app: &mut App| {
            let _ = app.update(Message::Menu(
                app.menu.generation,
                context_menu::Event::Open(target, Point::ORIGIN),
            ));
            assert!(app.menu.state.is_open());
        };
        open(&mut app);
        let stale = activate(&app, Command::Center);
        let _ = app.update(Message::LanguageSelected(language));
        assert!(!app.menu.state.is_open());
        assert_eq!(app.status, app.tr("language_saved"));
        assert_eq!(
            win32::tray::current_menu_labels(),
            [
                app.tr("tray_open"),
                app.tr("check_update"),
                app.tr("tray_exit")
            ]
        );
        assert_eq!(app.view.mode(), ViewMode::Layout);
        assert_eq!(app.view.group.items()[1].label, app.tr("a11y_view_layout"));
        open(&mut app);
        let _ = app.update(stale);
        assert_eq!(
            app.menu
                .state
                .menu()
                .item(MenuItem::Command(Command::Center))
                .unwrap()
                .label,
            app.tr("center")
        );
        let screen = MenuItem::Command(Command::MoveToScreen(app.screens[0].target()));
        assert!(app
            .menu
            .state
            .menu()
            .item(screen)
            .unwrap()
            .label
            .starts_with(&app.screen_label(0)));
        assert_eq!(
            app.menu
                .state
                .menu()
                .item(MenuItem::Template(LayoutTemplate::LeftHalf))
                .unwrap()
                .label,
            app.tr("template_left_half")
        );
        let _ = app.update(Message::LanguageSelected(language));
        assert!(!app.menu.state.is_open());
        let _ = app.update(Message::ThemeChanged(toggle_group::Event::Toggle(theme)));
        assert_eq!(app.view.theme(), theme);
        let reopened = App::new(&[]);
        assert_eq!(reopened.language_mode, language);
        assert_eq!(reopened.language, app.language);
        assert_eq!(reopened.view.theme(), theme);
        assert_eq!(reopened.privacy_mode, PrivacyMode::Hidden);
        assert_eq!(reopened.preview_source(), preview::Source::Icon);
        assert_eq!(app.preview_source(), preview::Source::Hidden);
        assert_eq!(
            settings::load(),
            Settings {
                language,
                theme,
                ..initial.clone()
            }
        );
        app.settings = Some(view::Section::ForegroundHotKey);
        let tree = app.accessibility_tree();
        assert!(tree.nodes.iter().all(|node| !node.name.trim().is_empty()));
        assert!(tree
            .nodes
            .iter()
            .any(|node| node.automation_id == "window-move:settings:language"
                && node.name.contains(app.language_label(language))));
        let selected = format!("window-move:settings:theme:{}", theme.storage());
        assert!(tree
            .nodes
            .iter()
            .any(|node| node.automation_id == selected && node.selected));
    }
    let _ = app.update(Message::PrivacySelected(PrivacyMode::Glass));
    assert_eq!(app.preview_source(), preview::Source::Glass);
    assert_eq!(app.status, app.tr("privacy_saved"));
    let _ = app.update(Message::LanguageSelected(LanguageMode::English));
    assert_eq!(App::new(&[]).privacy_mode, PrivacyMode::Glass);
    let _ = app.update(Message::GlassBlurChanged(40));
    assert_eq!(settings::load().glass_blur, 50);
    let _ = app.update(Message::GlassBlurReleased);
    assert_eq!(App::new(&[]).glass_blur, 40);
    assert!(!app.show_cross_screen_drag_thumbnail);
    let _ = app.dispatch(Message::ToggleDragThumbnail);
    assert!(app.show_cross_screen_drag_thumbnail);
    assert!(App::new(&[]).show_cross_screen_drag_thumbnail);
    let tree = app.accessibility_tree();
    let switch = tree.find(crate::app::a11y::HIDE_DRAG_THUMBNAIL).unwrap();
    assert!(!tree.nodes[switch].selected);

    // Exercise the successful reset path without registering hotkeys or
    // touching the user's Windows startup entry.
    let defaults = Settings::default();
    settings::save(&defaults).unwrap();
    app.recording = Some(recorder::Action::Toggle);
    app.hotkey_errors[1] = Some(std::io::Error::other("busy"));
    let _ = app.apply_defaults(&defaults);
    assert_eq!(
        app.configured,
        [defaults.toggle, defaults.move_foreground, None]
    );
    assert_eq!(app.hotkey_disabled, [false, false, false]);
    assert!(app.recording.is_none() && app.hotkey_errors.iter().all(Option::is_none));
    assert_eq!(app.privacy_mode, PrivacyMode::Normal);
    assert_eq!(app.glass_blur, 50);
    assert!(!app.show_cross_screen_drag_thumbnail);
    assert!(!App::new(&[]).show_cross_screen_drag_thumbnail);
    assert_eq!(App::new(&[]).glass_blur, 50);
    assert_eq!(app.preview_source(), preview::Source::Normal);
    assert_eq!(app.thumb, ThumbnailMode::Large);
    assert_eq!(app.view.theme(), ThemeMode::System);
    assert_eq!(app.language_mode, LanguageMode::System);
    assert_eq!(win32::tray::current_menu_labels()[0], app.tr("tray_open"));
    assert_eq!(app.language, App::new(&[]).language);
    assert_eq!(app.status, app.tr("reset_done"));

    // Block the atomic save in the private profile. Neither choice nor
    // localized controls should jump ahead of the persisted values.
    std::fs::create_dir(settings::path().with_extension("txt.tmp")).unwrap();
    let _ = app.dispatch(Message::ToggleDragThumbnail);
    assert!(app.show_cross_screen_drag_thumbnail);
    assert!(!settings::load().show_cross_screen_drag_thumbnail);
    assert!(app
        .status
        .starts_with(app.tr("save_failed").trim_end_matches("{error}")));
    let _ = app.update(Message::GlassBlurChanged(75));
    let _ = app.update(Message::GlassBlurReleased);
    assert_eq!(app.glass_blur, 75);
    assert_eq!(settings::load().glass_blur, 50);
    assert!(app
        .status
        .starts_with(app.tr("save_failed").trim_end_matches("{error}")));
    assert!(!app.status.contains("{error}"));
    let _ = app.update(Message::LanguageSelected(LanguageMode::TraditionalChinese));
    assert_eq!(app.language_mode, LanguageMode::System);
    let _ = app.update(Message::ThemeChanged(toggle_group::Event::Toggle(
        ThemeMode::Dark,
    )));
    assert_eq!(app.view.theme(), ThemeMode::System);
    assert_eq!(settings::load(), defaults);
    assert!(app.status.contains("Windows"));
    let _ = app.update(Message::PrivacySelected(PrivacyMode::Hidden));
    assert_eq!(app.preview_source(), preview::Source::Hidden);
    assert!(app.status.contains("Windows"));
    assert!(!app.status.contains("{error}"));
    assert_eq!(settings::load(), defaults);
    let tmp = settings::path().with_extension("txt.tmp");
    if tmp.is_dir() {
        let _ = std::fs::remove_dir_all(&tmp);
    } else {
        let _ = std::fs::remove_file(&tmp);
    }
    let _ = std::fs::remove_file(settings::path());
}

#[test]
fn localized_rows_actions_and_accessible_names() {
    for (mode, screen, states, close) in [
        (
            LanguageMode::SimplifiedChinese,
            "屏幕 1",
            ["正常", "最小化", "最大化"],
            "关闭",
        ),
        (
            LanguageMode::TraditionalChinese,
            "螢幕 1",
            ["正常", "最小化", "最大化"],
            "關閉",
        ),
        (
            LanguageMode::English,
            "Screen 1",
            ["Normal", "Minimized", "Maximized"],
            "Close",
        ),
    ] {
        let mut app = fixture(mode, ThemeMode::Light);
        for (state, label) in [
            WindowState::Normal,
            WindowState::Minimized,
            WindowState::Maximized,
        ]
        .into_iter()
        .zip(states)
        {
            app.windows[0].state = state;
            assert_eq!(
                app.window_meta(&app.windows[0]),
                format!("{screen} · 1256x1038 · {label}")
            );
            let tree = app.accessibility_tree();
            assert!(tree
                .nodes
                .iter()
                .any(|node| node.hwnd == Some(11) && node.name.contains(label)));
        }
        app.windows[0].title = "{state} {program}".into();
        app.windows[0].topmost = true;
        let tree = app.accessibility_tree();
        let row = tree
            .nodes
            .iter()
            .find(|node| node.hwnd == Some(11))
            .unwrap();
        assert!(row.name.contains("{state} {program}"));
        assert!(row.name.contains(app.tr("pinned")));
        assert!(app.window_meta(&app.windows[0]).ends_with(app.tr("pinned")));
        assert!(tree
            .nodes
            .iter()
            .any(|node| node.name == app.screen_label(0)));
        press_row(&mut app, 0, Button::Right);
        let menu = app.menu.state.menu();
        assert_eq!(
            menu.item(MenuItem::Command(Command::Action(WindowAction::Close)))
                .unwrap()
                .label,
            close
        );
        for (key, command) in ACTIONS {
            let label = &menu.item(MenuItem::Command(command)).unwrap().label;
            assert!(!label.is_empty());
            assert_eq!(label, app.tr(key));
        }
    }
}

#[test]
fn diagnostics_keep_cli_text_and_fill_in_the_active_language() {
    use crate::i18n::errors;
    use std::io::Error;
    let stale = Error::other(errors::STALE_HANDLE);
    let restore = Error::other(errors::RESTORE_FIRST);
    assert_eq!(stale.to_string(), "stale window handle");
    assert_eq!(restore.to_string(), "请先还原窗口后再应用模板");
    for (mode, handle, template) in [
        (LanguageMode::SimplifiedChinese, "句柄", "模板"),
        (LanguageMode::TraditionalChinese, "控制代碼", "範本"),
        (LanguageMode::English, "handle", "template"),
    ] {
        let mut app = fixture(mode, ThemeMode::Light);
        assert!(app.failure("action_failed", &stale).contains(handle));
        assert!(app.failure("template_failed", &restore).contains(template));
        let _ = app.update(Message::UpdateChecked(
            crate::update_check::UpdateOutcome::WindowsError(12029),
        ));
        assert!(app.status.contains("12029"));
        assert!(!app.status.contains('{'));
    }
}

#[test]
fn recorder_click_and_chord_share_a_batch() {
    use super::super::batch::press;
    use iced::advanced::widget::{operation::focusable::Focusable, Id, Operation};
    #[derive(Default)]
    struct RecordButton(Option<Point>);
    impl Operation for RecordButton {
        fn traverse(&mut self, visit: &mut dyn FnMut(&mut dyn Operation)) {
            visit(self);
        }
        fn focusable(&mut self, id: Option<&Id>, bounds: iced::Rectangle, _: &mut dyn Focusable) {
            if id == Some(&Id::new("toggle-binding")) {
                self.0 = Some(bounds.center());
            }
        }
    }
    let mut app = fixture(LanguageMode::English, ThemeMode::Dark);
    app.settings = Some(view::Section::ForegroundHotKey);
    let mut renderer = iced::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.));
    let mut ui = UserInterface::build(
        app.view(),
        Size::new(1080., 760.),
        Cache::default(),
        &mut renderer,
    );
    let mut button = RecordButton::default();
    ui.operate(&renderer, &mut button);
    let position = button.0.unwrap();
    let mut messages = Vec::new();
    let _ = ui.update(
        &[
            iced::Event::Mouse(mouse::Event::CursorMoved { position }),
            iced::Event::Mouse(ButtonPressed(Button::Left)),
            iced::Event::Mouse(mouse::Event::ButtonReleased(Button::Left)),
            press(Key::Character("f".into()), Modifiers::CTRL, None),
        ],
        mouse::Cursor::Available(position),
        &mut renderer,
        &mut clipboard::Null,
        &mut messages,
    );
    drop(ui);
    for message in &messages {
        let _ = app.update(message.clone());
    }
    assert!(app.status.contains("Ctrl + F"), "{messages:?}");
    assert_eq!(
        app.hotkey_focus,
        Some(recorder::Control::Record(recorder::Action::Toggle))
    );
}

#[test]
#[ignore = "renders synthetic recorder controls with tiny-skia"]
fn render_recorder_fixtures() {
    use iced::advanced::widget::operation::focusable;
    for (mode, lang) in [
        (LanguageMode::SimplifiedChinese, "cn"),
        (LanguageMode::TraditionalChinese, "tw"),
        (LanguageMode::English, "en"),
    ] {
        for (theme, tone) in [(ThemeMode::Light, "light"), (ThemeMode::Dark, "dark")] {
            for size in [Size::new(1080., 760.), Size::new(480., 320.)] {
                let mut app = fixture(mode, theme);
                app.settings = Some(view::Section::ForegroundHotKey);
                app.configured[0] =
                    crate::global_hotkey::HotKey::parse("ctrl+alt+shift+win+backspace");
                app.hotkey_errors[0] = Some(std::io::Error::from_raw_os_error(1409));
                for scale in [1., 1.25, 1.5, 2.] {
                    let mut renderer = iced::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.));
                    let mut ui =
                        UserInterface::build(app.view(), size, Cache::default(), &mut renderer);
                    ui.operate(
                        &renderer,
                        &mut focusable::focus("foreground-enabled".into()),
                    );
                    let mut messages = Vec::new();
                    let _ = ui.update(
                        &[
                            key(Named::Tab),
                            key(Named::Enter),
                            iced::Event::Keyboard(iced::keyboard::Event::ModifiersChanged(
                                Modifiers::CTRL | Modifiers::LOGO,
                            )),
                        ],
                        mouse::Cursor::Unavailable,
                        &mut renderer,
                        &mut clipboard::Null,
                        &mut messages,
                    );
                    let cache = ui.into_cache();
                    for message in messages {
                        let _ = app.update(message);
                    }
                    assert_eq!(app.recording, Some(recorder::Action::Move));
                    assert_eq!(app.hotkey_caps(recorder::Action::Move), ["Ctrl", "Win"]);
                    let name = format!("recorder-{lang}-{tone}-{scale}");
                    draw_with_cache(&app, size, scale, &name, cache);
                    app.cancel_recording();
                }
            }
        }
    }
}

#[test]
#[ignore = "renders localized synthetic fixtures with tiny-skia"]
fn render_localized_fixtures() {
    for (mode, lang) in [
        (LanguageMode::SimplifiedChinese, "cn"),
        (LanguageMode::TraditionalChinese, "tw"),
        (LanguageMode::English, "en"),
    ] {
        for (theme, tone) in [(ThemeMode::Light, "light"), (ThemeMode::Dark, "dark")] {
            let mut app = fixture(mode, theme);
            for (size, scale) in [(Size::new(1080., 760.), 1.), (Size::new(480., 320.), 1.5)] {
                let name = |part| format!("{lang}-{tone}-{part}");
                app.settings = None;
                draw(&app, size, scale, &name("list"));
                press_row(&mut app, 0, Button::Right);
                draw(&app, size, scale, &name("menu"));
                super::super::key(&mut app, Named::ArrowDown);
                super::super::key(&mut app, Named::ArrowRight);
                draw(&app, size, scale, &name("screens"));
                app.menu.cancel();
                app.settings = Some(view::Section::ForegroundHotKey);
                draw(&app, size, scale, &name("choices"));
                let mut cache = Cache::default();
                let y = if size.width == 480. { 178. } else { 140. };
                let _ = click_at(&app, size, &mut cache, size.width - 120., y);
                draw_with_cache(&app, size, scale, &name("languages"), cache);
                app.settings = None;
                app.view
                    .group
                    .update(toggle_group::Event::Toggle(ViewMode::Layout));
                draw(&app, size, scale, &name("layout"));
                let target = app.windows[0].target();
                let _ = app.update(Message::Menu(
                    app.menu.generation,
                    context_menu::Event::Open(target, Point::new(90., 50.)),
                ));
                draw(&app, size, scale, &name("layout-menu"));
                open_templates(&mut app);
                draw(&app, size, scale, &name("templates"));
                app.menu.cancel();
                app.view
                    .group
                    .update(toggle_group::Event::Toggle(ViewMode::List));
            }
        }
    }
}
