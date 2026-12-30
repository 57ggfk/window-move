pub(crate) mod a11y;
mod arrange;
mod canvas;
mod commands;
mod drag;
mod hidden;
mod hotkeys;
mod input;
mod lifecycle;
mod list;
mod list_drag;
#[cfg(test)]
mod list_drag_tests;
mod menu;
mod multi_select;
mod preview;
#[cfg(test)]
mod range_select_tests;
mod shortcuts;
mod strip;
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

use crate::global_hotkey::HotKeyEvent;
use crate::i18n::{tr, Language};
use crate::ignore::{is_ignored, parse_rules, IgnoreRule};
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
use std::collections::BTreeSet;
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
    ListRangeSelect(usize, bool, bool),
    ListBounds(iced::Rectangle),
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
    HideForegroundHotKeyInput(String),
    IgnoreInput(String),
    SaveHotKey,
    SaveForegroundHotKey,
    SaveHideForegroundHotKey,
    SaveIgnoreRules,
    ClearIgnoreRules,
    RemoveIgnoreRule(IgnoreRule),
    HideSelected,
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
    ShowHiddenPanel(bool),
    HiddenPress(usize),
    HiddenDoubleClick(usize),
    HiddenRestore(usize, bool),
    HiddenRestoreSelected,
    HiddenRestoreAll,
    HiddenRestoreToScreen(usize, usize),
    HiddenRestoreSelectedToScreen(usize),
    HiddenRestoreAllToScreen(usize),
    UndoHidden,
    ViewChanged(toggle_group::Event<ViewMode>),
    Direction(LayoutDirection),
    ThumbnailMode(ThumbnailMode),
    Query(String),
    ShiftPressed(bool),
    ListScrolled(f32),
    LayoutScroll(i32),
    StripScroll(crate::model::ScreenTarget, i32),
    StripPress(WindowTarget, iced::Point),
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
    ArrangeCurrentPreview(crate::templates::LayoutTemplate),
    ArrangeSelectedPreview(crate::templates::LayoutTemplate),
    ArrangeScreen(usize),
    ConfirmArrange,
    CancelArrange,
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
    arrange_preview: Option<arrange::ArrangePreview>,
    control_pressed: bool,
    shift_pressed: bool,
    drag: Option<Drag>,
    list_drag_panel: Option<list_drag::Panel>,
    list_bounds: iced::Rectangle,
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
    strip_offsets: std::collections::HashMap<usize, usize>,
    manager_topmost: bool,
    manager_window_id: Option<iced::window::Id>,
    previews: PreviewCache,
    manager_hwnd: usize,
    manager_state: lifecycle::ManagerState,
    hotkeys: crate::win32::Bindings,
    hotkey_errors: [Option<(String, std::io::Error)>; 3],
    hotkey_setting: String,
    foreground_hotkey_setting: String,
    hide_foreground_hotkey_setting: String,
    ignore_input: String,
    ignore_rules: Vec<IgnoreRule>,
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
    hidden_panel: bool,
    hidden: crate::hidden::HiddenStore,
    hidden_selected: BTreeSet<usize>,
    last_hidden: Vec<crate::hidden::HiddenWindow>,
    hidden_flash: bool,
    exiting: bool,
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
            hide_foreground_hotkey_setting: settings
                .hide_foreground
                .map_or_else(|| "off".into(), |key| key.to_storage()),
            ignore_input: settings.ignore_rules.join(";"),
            ignore_rules: parse_rules(&settings.ignore_rules.join(";")),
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
            hidden: crate::hidden::HiddenStore::load(),
            hidden_panel: false,
            hidden_selected: BTreeSet::new(),
            last_hidden: Vec::new(),
            hidden_flash: false,
            exiting: false,
            thumb: match settings.thumb {
                crate::settings::ThumbnailMode::Large => ThumbnailMode::Large,
                crate::settings::ThumbnailMode::Small => ThumbnailMode::Small,
                crate::settings::ThumbnailMode::Compact => ThumbnailMode::Compact,
            },
            direction: settings.direction,
            ..Self::default()
        };
        app.apply_choices(settings.language, settings.theme);
        app.hidden_panel = app.hidden.begin_session();
        app.sync_hidden_tray();
        if args.iter().any(|arg| arg == "layout") {
            app.view
                .group
                .update(toggle_group::Event::Toggle(ViewMode::Layout));
        }
        app
    }

    fn startup(args: &[String]) -> Self {
        let mut app = Self::new(args);
        app.refresh();
        if app.hidden_panel && app.status.is_empty() {
            app.status = app
                .tr("hidden_crash_notice")
                .replace("{count}", &app.hidden.len().to_string());
        }
        app
    }

    pub(super) fn selected_window(&self) -> Option<&WindowInfo> {
        self.selected
            .and_then(|sel| self.windows.iter().find(|w| w.hwnd == sel))
    }

    fn template_target(&self) -> Option<WindowTarget> {
        if self.is_batch_selection()
            || self.batch_preview().is_some()
            || self.arrange_preview.is_some()
        {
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
        self.sync_hidden_tray();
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

    fn save_ignore_settings(&mut self, current: &crate::settings::Settings) -> iced::Task<Message> {
        self.ignore_input = current.ignore_rules.join(";");
        self.ignore_rules = parse_rules(&self.ignore_input);
        self.previews.clear();
        self.refresh();
        self.capture_previews()
    }

    fn apply_ignore_filter(&mut self) {
        self.previews.clear();
        self.windows
            .retain(|win| !is_ignored(win, &self.ignore_rules));
        self.selected = self
            .selected
            .filter(|hwnd| self.windows.iter().any(|win| win.hwnd == *hwnd));
        self.multi_select.range.drop_stale(&self.windows);
        self.multi_select.selected = self.multi_select.range.selected.clone();
        self.multi_select.preview = None;
        self.arrange_preview = None;
        self.last_move = None;
        self.layout_scroll = self.layout_scroll.min(self.layout_max_scroll());
        self.reveal_strip_items();
    }

    #[cfg(test)]
    fn add_ignore_rule(&mut self, rule: IgnoreRule) -> bool {
        if self.ignore_rules.contains(&rule) {
            return false;
        }
        self.ignore_rules.push(rule);
        self.ignore_input = crate::ignore::serialize_rules(&self.ignore_rules).join(";");
        self.apply_ignore_filter();
        true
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
            let mut app = App::startup(&args);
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
        ..Default::default()
    })
    .centered()
    .exit_on_close_request(false)
    .subscription(App::subscription)
    .window_size(iced::Size::new(1080.0, 760.0))
    .title("window-move · Window Move")
    .level(iced::window::Level::AlwaysOnTop)
    .run()
}

impl App {
    fn subscription(&self) -> iced::Subscription<Message> {
        let display = iced::event::listen_with(|event, _, _| match event {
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
            iced::window::close_requests().map(|_| Message::CloseRequested),
            if self.hidden() {
                iced::Subscription::none()
            } else {
                iced::Subscription::run_with(
                    tracking::WatchDesktop::new(self.ignore_rules.clone()),
                    tracking::WatchDesktop::run,
                )
            },
        ])
    }
}
