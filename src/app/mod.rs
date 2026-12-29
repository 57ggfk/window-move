pub(crate) mod a11y;
mod canvas;
mod commands;
mod drag;
mod hotkeys;
mod input;
mod lifecycle;
mod list;
mod menu;
mod multi_select;
mod preview;
mod shortcuts;
mod system_theme;
mod tracking;
mod update;
mod view;

#[cfg(test)]
mod interaction_tests;
#[cfg(test)]
mod menu_tests;
#[cfg(test)]
mod shortcut_tests;
#[cfg(test)]
mod view_tests;

use crate::exclusion::{parse_rules, ExclusionRule};
use crate::global_hotkey::HotKeyEvent;
use crate::i18n::{tr, Language};
use crate::layout::LayoutDirection;
use crate::model::{is_offscreen, Screen, WindowInfo, WindowPlacement, WindowState, WindowTarget};
use crate::settings::{LanguageMode, PrivacyMode, ThemeMode};
use crate::templates::UndoBatch;
use commands::Command;
use drag::Drag;
use iced::Size;
use iced_cube::{context_menu, toggle_group};
use menu::{MenuItem, WindowMenu};
use preview::{Preview, PreviewCache};
use system_theme::SystemThemeMessage;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ViewMode {
    List,
    Layout,
}

struct ViewSelector {
    themes: toggle_group::State<ThemeMode>,
    group: toggle_group::State<ViewMode>,
    tools: iced_cube::toolbar::State<view::Tool>,
}

impl Default for ViewSelector {
    fn default() -> Self {
        Self::new(Language::default(), ViewMode::List, ThemeMode::System)
    }
}

impl ViewSelector {
    fn new(language: Language, mode: ViewMode, theme: ThemeMode) -> Self {
        Self {
            tools: view::tools(language),
            group: toggle_group::State::single([
                toggle_group::item(ViewMode::List, tr(language, "a11y_view_list")),
                toggle_group::item(ViewMode::Layout, tr(language, "a11y_view_layout")),
            ])
            .required(true)
            .with_selected([mode]),
            themes: toggle_group::State::single([
                toggle_group::item(ThemeMode::System, tr(language, "system_default")),
                toggle_group::item(ThemeMode::Light, tr(language, "light_theme")),
                toggle_group::item(ThemeMode::Dark, tr(language, "dark_theme")),
            ])
            .required(true)
            .with_selected([theme]),
        }
    }

    fn theme(&self) -> ThemeMode {
        self.themes.selected_one().expect("a theme is required")
    }

    fn mode(&self) -> ViewMode {
        self.group.selected_one().expect("a view is required")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum ThumbnailMode {
    #[default]
    Large,
    Small,
    Compact,
}

#[derive(Debug, Clone)]
enum Message {
    Shortcut(shortcuts::Shortcut),
    ControlPressed(bool),
    Composing(bool),
    Blur,
    Focus,
    SearchSubmitted,
    Refresh,
    Tool(iced_cube::toolbar::Event<view::Tool>),
    ListPress(usize),
    ListDragStart(usize, f32, f32),
    ListDragMove(f32, f32),
    ListDragEnd,
    ListDropTarget(crate::model::ScreenTarget),
    GlobalHotKey(HotKeyEvent),
    CloseRequested,
    ManagerCloseRequested,
    ManagerReady(usize),
    SystemThemeChanged(SystemThemeMessage),
    ThemeChanged(toggle_group::Event<ThemeMode>),
    HotKeyInput(String),
    ForegroundHotKeyInput(String),
    ExclusionInput(String),
    SaveHotKey,
    SaveForegroundHotKey,
    SaveExclusionRules,
    ClearExclusionRules,
    PrivacySelected(PrivacyMode),
    LanguageSelected(LanguageMode),
    ToggleStartup,
    CloseActionSelected(crate::settings::CloseAction),
    CheckUpdate,
    UpdateChecked(crate::update_check::UpdateOutcome),
    Tray(crate::win32::tray::TrayEvent),
    ThumbnailModeSelected(ThumbnailMode),
    RestoreDefaults,
    SettingsSection(Option<view::Section>),
    ShowOffscreenPanel(bool),
    ViewChanged(toggle_group::Event<ViewMode>),
    Direction(LayoutDirection),
    ThumbnailMode(ThumbnailMode),
    Query(String),
    ListScrolled(f32),
    LayoutScroll(i32),
    LayoutResized(iced::Size),
    DisplayScale(f32),
    DragStart(usize, f32, f32, f32, f32),
    DragMove(f32, f32, f32, f32),
    DragEnd,
    CardReleased(iced::Point),
    Menu(u64, context_menu::Event<MenuItem, WindowTarget>),
    TemplateMenu(u64, iced_cube::dropdown_menu::Event<menu::TemplateMenuItem>),
    TemplateMenuToggle,
    Run(WindowTarget, Command),
    UndoMove,
    SaveLayoutPreview,
    RestoreLayoutPreview,
    BatchMovePreview(usize),
    BatchTemplatePreview(crate::templates::LayoutTemplate),
    ResolveRestoreMatch(usize, usize),
    ConfirmBatch,
    CancelBatch,
    ToggleManagerTopmost,
    WindowId(Option<iced::window::Id>),
    DesktopScreensChanged(Vec<crate::model::Screen>),
    DesktopWindowListChanged,
    DesktopWindowPlacement(usize, Option<WindowPlacement>),
    PreviewReady(usize, u64, Preview),
}

#[derive(Default)]
struct App {
    composing: bool,
    blurred: bool,
    screens: Vec<Screen>,
    windows: Vec<WindowInfo>,
    view: ViewSelector,
    menu: WindowMenu,
    template_menu: menu::TemplateMenu,
    selected: Option<usize>,
    multi_select: multi_select::BatchState,
    control_pressed: bool,
    drag: Option<Drag>,
    last_click: Option<drag::CardClick>,
    last_move: Option<UndoBatch>,
    thumb: ThumbnailMode,
    direction: LayoutDirection,
    query: String,
    status: String,
    layout_viewport: Size,
    display_scale: f32,
    list_scroll_y: f32,
    layout_scroll: i32,
    manager_topmost: bool,
    manager_window_id: Option<iced::window::Id>,
    previews: PreviewCache,
    manager_hwnd: usize,
    manager_state: lifecycle::ManagerState,
    hotkeys: crate::win32::Bindings,
    hotkey_errors: [Option<(String, std::io::Error)>; 2],
    hotkey_setting: String,
    foreground_hotkey_setting: String,
    exclusion_input: String,
    exclude_rules: Vec<ExclusionRule>,
    privacy_mode: PrivacyMode,
    language_mode: LanguageMode,
    language: Language,
    startup_mode: crate::settings::StartupMode,
    close_action: crate::settings::CloseAction,
    tray_unavailable: bool,
    tray_hint_shown: bool,
    update_checking: bool,
    system_dark: bool,
    settings: Option<view::Section>,
    offscreen_panel: bool,
}

impl App {
    fn new(args: &[String]) -> Self {
        let settings = crate::settings::load();
        let mut app = Self {
            display_scale: 1.0,
            manager_topmost: true,
            hotkey_setting: settings
                .toggle
                .map_or_else(|| "off".into(), |key| key.to_storage()),
            foreground_hotkey_setting: settings
                .move_foreground
                .map_or_else(|| "off".into(), |key| key.to_storage()),
            exclusion_input: settings.exclude_rules.join(";"),
            exclude_rules: parse_rules(&settings.exclude_rules.join(";")),
            privacy_mode: settings.privacy_mode,
            close_action: settings.close_action,
            tray_hint_shown: settings.tray_hint_shown,
            language_mode: settings.language,
            language: crate::i18n::Language::resolve(
                settings.language,
                crate::win32::user_default_ui_language(),
            ),
            startup_mode: if crate::win32::autostart_enabled() {
                crate::settings::StartupMode::Auto
            } else {
                crate::settings::StartupMode::Manual
            },
            update_checking: false,
            system_dark: crate::win32::system_uses_dark(),
            thumb: match settings.thumb {
                crate::settings::ThumbnailMode::Large => ThumbnailMode::Large,
                crate::settings::ThumbnailMode::Small => ThumbnailMode::Small,
                crate::settings::ThumbnailMode::Compact => ThumbnailMode::Compact,
            },
            direction: settings.direction,
            ..Self::default()
        };
        app.apply_choices(settings.language, settings.theme);
        if args.iter().any(|arg| arg == "layout") {
            app.view
                .group
                .update(toggle_group::Event::Toggle(ViewMode::Layout));
        }
        app
    }

    pub(super) fn selected_window(&self) -> Option<&WindowInfo> {
        self.selected
            .and_then(|sel| self.windows.iter().find(|w| w.hwnd == sel))
    }

    fn template_target(&self) -> Option<WindowTarget> {
        if self.is_batch_selection() || self.batch_preview().is_some() {
            return None;
        }
        match self.view.mode() {
            ViewMode::List => self.visible_target(),
            ViewMode::Layout => self.selected_window().map(WindowInfo::target),
        }
    }

    fn apply_choices(&mut self, mode: LanguageMode, theme: ThemeMode) {
        self.language_mode = mode;
        self.language = Language::resolve(mode, crate::win32::user_default_ui_language());
        self.view = ViewSelector::new(self.language, self.view.mode(), theme);
        crate::win32::set_tray_language(self.language);
    }

    fn tr(&self, key: &str) -> &'static str {
        crate::i18n::tr(self.language, key)
    }

    fn failure(&self, key: &str, error: &std::io::Error) -> String {
        self.tr(key).replace(
            "{error}",
            &crate::i18n::errors::describe(self.language, error),
        )
    }

    fn palette(&self) -> crate::theme::ThemePalette {
        crate::theme::ThemePalette::resolve(self.view.theme(), self.system_dark).1
    }

    fn offscreen_candidates(&self) -> Vec<WindowInfo> {
        self.windows
            .iter()
            .filter(|win| {
                win.state == WindowState::Normal && is_offscreen(&win.rect, &self.screens)
            })
            .cloned()
            .collect()
    }

    fn save_privacy_settings(
        &mut self,
        current: &crate::settings::Settings,
    ) -> iced::Task<Message> {
        self.exclusion_input = current.exclude_rules.join(";");
        self.exclude_rules = parse_rules(&self.exclusion_input);
        self.previews.clear();
        self.refresh();
        self.capture_previews()
    }
}

pub(crate) fn run(
    args: Vec<String>,
    toggle: crate::win32::GlobalHotKey,
    _tray: crate::win32::tray::Tray,
) -> iced::Result {
    let hotkey_window = toggle.hwnd();
    iced::application(
        move || {
            let mut app = App::new(&args);
            app.refresh();
            app.register_hotkeys(hotkey_window);
            crate::win32::a11y::publish(app.accessibility_tree());
            let task = iced::Task::batch([
                iced::window::latest().map(Message::WindowId),
                app.capture_previews(),
            ]);
            (app, task)
        },
        |app: &mut App, message: Message| {
            let task = app.update(message);
            if !app.hidden() {
                crate::win32::a11y::publish(app.accessibility_tree());
            }
            task
        },
        App::view,
    )
    .theme(|app: &App| app.palette().iced_theme())
    .window(iced::window::Settings {
        min_size: Some(Size::new(480.0, 320.0)),
        exit_on_close_request: false,
        ..Default::default()
    })
    .centered()
    .subscription(App::subscription)
    .window_size(iced::Size::new(1080.0, 760.0))
    .title("window-move · Window Move")
    .level(iced::window::Level::AlwaysOnTop)
    .run()
}

impl App {
    fn subscription(&self) -> iced::Subscription<Message> {
        let display = iced::event::listen_with(|event, _, _| match event {
            iced::Event::Window(iced::window::Event::CloseRequested) => {
                Some(Message::CloseRequested)
            }
            iced::Event::Window(iced::window::Event::Rescaled(scale)) => {
                Some(Message::DisplayScale(scale))
            }
            _ => None,
        });
        let close_request =
            crate::win32::close_request_subscription().map(|_| Message::ManagerCloseRequested);
        iced::Subscription::batch([
            display,
            close_request,
            if self.manager_hwnd == 0 {
                iced::Subscription::none()
            } else {
                iced::Subscription::batch([
                    crate::win32::hotkey_subscription().map(Message::GlobalHotKey),
                    crate::win32::tray_subscription().map(Message::Tray),
                ])
            },
            system_theme::subscription().map(Message::SystemThemeChanged),
            crate::update_check::subscription().map(Message::UpdateChecked),
            if self.hidden() {
                iced::Subscription::none()
            } else {
                iced::Subscription::run_with(
                    tracking::WatchDesktop::new(self.exclude_rules.clone()),
                    tracking::WatchDesktop::run,
                )
            },
        ])
    }
}
