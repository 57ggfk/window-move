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
mod recorder;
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
use std::collections::{BTreeMap, BTreeSet};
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
    Recorder(recorder::Event),
    IgnoreInput(String),
    SaveIgnoreRules,
    ClearIgnoreRules,
    RemoveIgnoreRule(IgnoreRule),
    HideSelected,
    PrivacySelected(PrivacyMode),
    /// Live slider value. Re-filters cached glass sources without recapturing.
    GlassBlurChanged(u32),
    /// Persist the slider value once the drag ends.
    GlassBlurReleased,
    ToggleDragThumbnail,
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
    ReconcileHidden,
    ShowHiddenPanel(bool),
    HiddenPress(crate::hidden::HiddenId),
    HiddenFocus(hidden::Focus),
    HiddenIcon(crate::hidden::HiddenId, Option<iced::widget::image::Handle>),
    HiddenRestoreSelected,
    HiddenRestoreAll,
    UndoHidden,
    ViewChanged(toggle_group::Event<ViewMode>),
    Direction(LayoutDirection),
    ThumbnailMode(ThumbnailMode),
    Query(String),
    ShiftPressed(bool),
    ListScrolled(f32),
    LayoutScroll(i32),
    LayoutScrollTo(i32),
    StripScroll(crate::model::ScreenTarget, i32),
    StripPress(WindowTarget, iced::Point),
    LayoutResized(iced::Size),
    DisplayScale(f32),
    DragStart(usize, f32, f32, f32, f32),
    DragMove(iced::Point, Size, std::time::Instant),
    DragFrame(std::time::Instant),
    DragMoved(std::sync::Arc<drag::MoveResult>),
    DragEnd,
    CardReleased(iced::Point),
    Menu(u64, context_menu::Event<MenuItem, WindowTarget>),
    Run(WindowTarget, Command),
    UndoMove,
    SaveLayoutPreview,
    RestoreLayoutPreview,
    BatchMovePreview(usize),
    BatchTemplatePreview(crate::templates::LayoutTemplate),
    ArrangeCurrentPreview(crate::templates::LayoutTemplate),
    ArrangeSelectedPreview(crate::templates::LayoutTemplate),
    ArrangeScreen(usize),
    ArrangeFocus(Option<arrange::Choice>),
    ArrangeToggle(arrange::Choice),
    ConfirmArrange,
    CancelArrange,
    ResolveRestoreMatch(usize, usize),
    ConfirmBatch,
    CancelBatch,
    ToggleManagerTopmost,
    WindowId(Option<iced::window::Id>),
    DesktopBaseline(tracking::DesktopSnapshot),
    DesktopScreensChanged(Vec<crate::model::Screen>),
    DesktopWindowListChanged,
    DesktopChanged {
        placements: Vec<(WindowTarget, Option<WindowPlacement>)>,
        reordered: bool,
    },
    ForegroundChanged(Option<WindowTarget>),
    PreviewReady(usize, u64, Preview, Option<preview::GlassCapture>),
    CheckPreviews(std::time::Instant),
}

#[derive(Default)]
struct App {
    composing: bool,
    blurred: bool,
    screens: Vec<Screen>,
    windows: Vec<WindowInfo>,
    z_order: Vec<WindowTarget>,
    z_order_deferred: bool,
    foreground: Option<WindowTarget>,
    recheck_order: std::sync::Arc<std::sync::atomic::AtomicBool>,
    view: ViewSelector,
    menu: WindowMenu,
    selected: Option<usize>,
    multi_select: multi_select::BatchState,
    arrange_preview: Option<crate::templates::ArrangePlan>,
    arrange_options: crate::templates::ArrangeOptions,
    arrange_focus: Option<arrange::Choice>,
    control_pressed: bool,
    shift_pressed: bool,
    drag: Option<Drag>,
    drag_trace: crate::drag_trace::Trace,
    drag_flight: Option<std::sync::Arc<drag::Flight>>,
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
    hotkey_errors: [Option<std::io::Error>; 3],
    configured: [Option<crate::global_hotkey::HotKey>; 3],
    hotkey_disabled: [bool; 3],
    recording: Option<recorder::Action>,
    hotkey_focus: Option<recorder::Control>,
    hotkey_modifiers: iced::keyboard::Modifiers,
    ignore_input: String,
    ignore_rules: Vec<IgnoreRule>,
    privacy_mode: PrivacyMode,
    /// Frosted glass blur strength from the settings slider.
    glass_blur: u32,
    show_cross_screen_drag_thumbnail: bool,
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
    hidden_selected: BTreeSet<crate::hidden::HiddenId>,
    hidden_focus: hidden::Focus,
    hidden_icons: BTreeMap<crate::hidden::HiddenId, Option<iced::widget::image::Handle>>,
    last_hidden: Vec<crate::hidden::HiddenId>,
    hidden_restore_notice: Option<String>,
    hidden_error: Option<hidden::LedgerError>,
    exiting: bool,
}

impl App {
    fn new(args: &[String]) -> Self {
        let settings = crate::settings::load();
        let mut app = Self {
            display_scale: 1.0,
            manager_topmost: true,
            configured: [
                settings.toggle,
                settings.move_foreground,
                settings.hide_foreground,
            ],
            hotkey_disabled: [
                !settings.toggle_enabled,
                !settings.move_foreground_enabled,
                !settings.hide_foreground_enabled,
            ],
            ignore_input: settings.ignore_rules.join(";"),
            arrange_options: settings.arrange,
            ignore_rules: parse_rules(&settings.ignore_rules.join(";")),
            privacy_mode: settings.privacy_mode,
            glass_blur: settings.glass_blur,
            show_cross_screen_drag_thumbnail: settings.show_cross_screen_drag_thumbnail,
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
        app.start_hidden_session();
        app
    }

    pub(super) fn selected_window(&self) -> Option<&WindowInfo> {
        self.selected
            .and_then(|sel| self.windows.iter().find(|w| w.hwnd == sel))
    }

    fn action_window(&self) -> Option<&WindowInfo> {
        self.selected_window().filter(|win| {
            self.view.mode() == ViewMode::Layout
                || crate::search::window_matches_query(win, &self.query)
        })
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
        if self
            .drag
            .as_ref()
            .is_some_and(|drag| !self.windows.iter().any(|win| win.hwnd == drag.hwnd))
        {
            self.cancel_drag();
        }
        self.sync_z_order();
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
            let task = app.with_hidden_icons(task);
            (app, task)
        },
        App::dispatch,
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
    fn dispatch(&mut self, message: Message) -> iced::Task<Message> {
        // Pending pointer samples change no accessible properties. Publish
        // the read-back placement (or the failure) when it actually arrives.
        let sample = matches!(message, Message::DragMove(..) | Message::DragFrame(_))
            && self
                .drag
                .as_ref()
                .is_some_and(|drag| !drag.list && !drag.minimized);
        let task = self.update(message);
        if !self.hidden() && (!sample || self.drag.is_none()) {
            self.drag_trace.measure("uia", || {
                crate::win32::a11y::publish(self.accessibility_tree())
            });
        }
        self.with_hidden_icons(task)
    }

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
                    iced::Subscription::run(crate::win32::a11y::drag_thumbnail_toggles)
                        .map(|_| Message::ToggleDragThumbnail),
                ])
            },
            system_theme::subscription().map(Message::SystemThemeChanged),
            crate::update_check::subscription().map(Message::UpdateChecked),
            iced::window::close_requests().map(|_| Message::CloseRequested),
            if self.hidden() {
                iced::Subscription::none()
            } else {
                iced::Subscription::run_with(
                    tracking::WatchDesktop::new(self),
                    tracking::WatchDesktop::run,
                )
            },
        ])
    }
}
