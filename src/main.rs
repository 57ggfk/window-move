#![cfg_attr(not(test), windows_subsystem = "windows")]

mod list_menu;
mod shortcuts;
mod win32;

#[cfg(test)]
mod interaction_tests;
#[cfg(test)]
mod shortcut_tests;

use iced::widget::{
    button, canvas, column, container, image, row, scrollable, text, text_input, Column,
};
use iced::{Alignment, Element, Length, Point, Rectangle, Size, Task};
use iced_cube::toggle_group::{self, toggle_group};
use iced_cube::{context_menu, dropdown_menu};
use list_menu::{Command, ListMenu, MenuItem, ACTIONS};
use std::collections::HashMap;
use win32::{
    apply_window_action, enumerate_screens, enumerate_windows, layout_card_rect, layout_dim_alpha,
    layout_draw_order, layout_geometry, move_window, move_window_to_screen, window_matches_query,
    LayoutDirection, LayoutGeometry, Rect, Screen, WindowAction, WindowInfo, WindowPlacement,
    WindowTarget,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ViewMode {
    List,
    Layout,
}

struct ViewSelector {
    group: toggle_group::State<ViewMode>,
}

impl Default for ViewSelector {
    fn default() -> Self {
        Self {
            group: toggle_group::State::single([
                toggle_group::item(ViewMode::List, "列表视图"),
                toggle_group::item(ViewMode::Layout, "布局视图"),
            ])
            .required(true),
        }
    }
}

impl ViewSelector {
    fn mode(&self) -> ViewMode {
        self.group.selected_one().expect("a view is required")
    }
}

#[cfg(test)]
mod view_tests;

#[cfg(test)]
mod menu_tests;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum ThumbnailMode {
    #[default]
    Large,
    Small,
    Compact,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Direction {
    #[default]
    Auto,
    Portrait,
}

const LIST_WIDTH: i32 = 320;
const MAX_LAYOUT_EDGE: i32 = 1920;

fn preview_width(rect: Rect, layout_scale: Option<f32>) -> i32 {
    let width = rect.width().max(1);
    let Some(scale) = layout_scale else {
        return width.min(LIST_WIDTH);
    };
    let long_edge = width.max(rect.height());
    let desired = (long_edge as f32 * scale * 1.25).ceil() as i32;
    let tier = (desired.clamp(640, MAX_LAYOUT_EDGE) as u32).next_multiple_of(320) as i32;
    let bounded = tier.min(long_edge);
    ((i64::from(width) * i64::from(bounded) / i64::from(long_edge)) as i32).max(1)
}

#[test]
fn layout_resolution_scales_in_steps_and_respects_source_size() {
    let landscape = Rect {
        right: 3840,
        bottom: 2160,
        ..Rect::default()
    };
    assert_eq!(preview_width(landscape, None), 320);
    assert_eq!(preview_width(landscape, Some(0.10)), 640);
    assert_eq!(preview_width(landscape, Some(0.11)), 640);
    assert_eq!(preview_width(landscape, Some(0.20)), 960);
    assert_eq!(preview_width(landscape, Some(0.30)), 1600);
    assert_eq!(preview_width(landscape, Some(1.0)), MAX_LAYOUT_EDGE);
    let portrait = Rect {
        right: 2160,
        bottom: 3840,
        ..Rect::default()
    };
    assert_eq!(preview_width(portrait, Some(1.0)), 1080);
    let small = Rect {
        right: 260,
        bottom: 120,
        ..Rect::default()
    };
    assert_eq!(preview_width(small, Some(3.0)), 260);
}

#[derive(Clone, Copy)]
struct PreviewRequest {
    generation: u64,
    width: i32,
    upgrade: bool,
}

#[derive(Debug, Clone)]
struct Preview {
    list: image::Handle,
    layout: image::Handle,
    captured: bool,
}

impl Preview {
    fn capture(hwnd: usize, rect: Rect, minimized: bool, max_width: i32) -> Self {
        if !minimized {
            if let Some((width, height, mut pixels)) = win32::capture_window(hwnd, max_width) {
                for pixel in pixels.chunks_exact_mut(4) {
                    pixel.swap(0, 2);
                    pixel[3] = 255;
                }
                let handle = image::Handle::from_rgba(width, height, pixels);
                return Self {
                    list: handle.clone(),
                    layout: handle,
                    captured: true,
                };
            }
        }
        let icon = win32::window_icon(hwnd);
        let list = notepad_placeholder(240, 136, icon.as_deref());
        let layout = if minimized {
            list.clone()
        } else {
            let ratio = rect.width().max(1) as f32 / rect.height().max(1) as f32;
            let width = (160.0 * ratio).round().clamp(128.0, 560.0) as usize;
            let height = (width as f32 / ratio).round().clamp(96.0, 384.0) as usize;
            notepad_placeholder(width, height, icon.as_deref())
        };
        Self {
            list,
            layout,
            captured: false,
        }
    }
}

fn pending_preview() -> &'static image::Handle {
    static PENDING: std::sync::OnceLock<image::Handle> = std::sync::OnceLock::new();
    PENDING.get_or_init(|| notepad_placeholder(240, 136, None))
}

fn notepad_placeholder(width: usize, height: usize, icon: Option<&[u8]>) -> image::Handle {
    let mut pixels = vec![255u8; width * height * 4];
    let mut fill = |left: usize, top: usize, span: usize, rows: usize, color: [u8; 3]| {
        for row in pixels.chunks_exact_mut(width * 4).skip(top).take(rows) {
            for pixel in row.chunks_exact_mut(4).skip(left).take(span) {
                pixel[..3].copy_from_slice(&color);
            }
        }
    };
    let chrome = [221, 232, 246];
    let ink = [81, 100, 125];
    let line = [220, 227, 236];
    let white = [255, 255, 255];
    let tab_width = (width / 2).min(width - 84);
    fill(0, 0, width, 40, chrome);
    fill(8, 4, tab_width - 4, 36, white);
    fill(6, 6, tab_width, 34, white);
    if tab_width > 64 {
        fill(46, 20, tab_width - 58, 4, line);
    }
    fill(width - 74, 21, 11, 2, ink);
    fill(width - 47, 16, 11, 11, ink);
    fill(width - 45, 18, 7, 7, chrome);
    for offset in 0..11 {
        fill(width - 22 + offset, 16 + offset, 2, 2, ink);
        fill(width - 12 - offset, 16 + offset, 2, 2, ink);
    }
    fill(0, 40, width, 18, [247, 249, 252]);
    for start in [12, 46, 80] {
        fill(start, 47, 22, 4, [188, 200, 217]);
    }
    fill(0, 58, width, 1, line);
    fill(12, 70, 2, 13, [50, 117, 204]);
    fill(0, height - 11, width, 11, [242, 246, 251]);
    fill(0, height - 11, width, 1, line);
    if icon.is_none() {
        fill(15, 10, 20, 24, [85, 146, 205]);
        fill(17, 15, 16, 17, white);
        for top in [18, 23, 28] {
            fill(19, top, 12, 2, chrome);
        }
    }
    if let Some(icon) = icon {
        let stride = win32::ICON_SIZE as usize * 4;
        for (row, source) in icon
            .chunks_exact(stride)
            .take(win32::ICON_SIZE as usize)
            .enumerate()
        {
            let start = ((row + 6) * width + 10) * 4;
            pixels[start..start + stride].copy_from_slice(source);
        }
    }
    image::Handle::from_rgba(width as u32, height as u32, pixels)
}

#[test]
fn placeholder_preserves_icon_and_white_page() {
    let color = [41, 167, 208, 255];
    let icon = color.repeat((win32::ICON_SIZE * win32::ICON_SIZE) as usize);
    for (width, height) in [(240, 136), (128, 384), (560, 96)] {
        let image::Handle::Rgba { pixels, .. } = notepad_placeholder(width, height, Some(&icon))
        else {
            panic!("missing placeholder pixels");
        };
        for (left, top) in [(10, 6), (41, 37)] {
            let offset = (top * width + left) * 4;
            assert_eq!(&pixels[offset..offset + 4], &color);
        }
        let page = (75 * width + width / 2) * 4;
        assert_eq!(&pixels[page..page + 4], &[255; 4]);
        assert!(pixels.chunks_exact(4).all(|pixel| pixel[..3] != [0; 3]));
    }
}

/// Truncate a title so it fits within `max_chars` display columns.
fn truncate_title(title: &str, max_chars: usize) -> String {
    if title.chars().count() <= max_chars {
        return title.to_string();
    }
    let mut out = String::new();
    for ch in title.chars().take(max_chars.saturating_sub(3)) {
        out.push(ch);
    }
    out.push_str("...");
    out
}

#[derive(Debug, Clone)]
enum Message {
    Shortcut(shortcuts::Shortcut),
    Composing(bool),
    Blur,
    SearchSubmitted,
    Refresh,
    ViewChanged(toggle_group::Event<ViewMode>),
    Direction(Direction),
    ThumbnailMode(ThumbnailMode),
    Query(String),
    Select(usize),
    RightClick(usize),
    ListScrolled(f32),
    LayoutScroll(i32),
    LayoutResized(iced::Size),
    DisplayScale(f32),
    DragStart(usize, f32, f32, f32, f32),
    DragMove(f32, f32, f32, f32),
    DragEnd,
    Menu(u64, context_menu::Event<MenuItem, WindowTarget>),
    Run(WindowTarget, Command),
    ToggleManagerTopmost,
    WindowId(Option<iced::window::Id>),
    WindowSettled(usize, Option<WindowPlacement>),
    PreviewReady(usize, u64, Preview),
}

#[derive(Default)]
struct PlacementWatch {
    previous: Option<Option<WindowPlacement>>,
    reported: bool,
}

impl PlacementWatch {
    fn observe(&mut self, placement: Option<WindowPlacement>) -> bool {
        if self.previous != Some(placement) {
            self.previous = Some(placement);
            self.reported = false;
            return false;
        }
        !self.reported
    }
}

fn watch_windows(handles: &[usize]) -> iced::futures::channel::mpsc::Receiver<Message> {
    let (mut sender, receiver) = iced::futures::channel::mpsc::channel(16);
    let mut watches: Vec<_> = handles
        .iter()
        .map(|&hwnd| (hwnd, PlacementWatch::default()))
        .collect();
    std::thread::spawn(move || {
        while !watches.is_empty() && !sender.is_closed() {
            std::thread::sleep(std::time::Duration::from_millis(150));
            for (hwnd, watch) in &mut watches {
                let placement = win32::window_placement(*hwnd);
                if watch.observe(placement) {
                    watch.reported = sender
                        .try_send(Message::WindowSettled(*hwnd, placement))
                        .is_ok();
                }
            }
        }
    });
    receiver
}

#[cfg(test)]
mod preview_tests {
    use super::*;
    use win32::WindowState;

    fn placement(width: i32, state: WindowState) -> WindowPlacement {
        WindowPlacement {
            rect: Rect {
                right: width,
                bottom: 720,
                ..Rect::default()
            },
            monitor: 1,
            state,
            topmost: false,
        }
    }

    #[test]
    fn resize_waits_for_stable_bounds_and_reports_once() {
        let mut watch = PlacementWatch::default();
        for width in [800, 1010, 1280] {
            assert!(!watch.observe(Some(placement(width, WindowState::Normal))));
        }
        let maximized = Some(placement(1280, WindowState::Maximized));
        assert!(!watch.observe(maximized));
        assert!(watch.observe(maximized));
        watch.reported = true;
        assert!(!watch.observe(maximized));
        assert!(!watch.observe(None));
        assert!(watch.observe(None));
    }

    #[test]
    fn changed_window_replaces_both_images_and_rejects_late_results() {
        let mut app = App::default();
        for hwnd in [1, 2] {
            app.windows.push(WindowInfo {
                hwnd,
                pid: 1,
                title: String::new(),
                program: String::new(),
                screen: 0,
                rect: placement(800, WindowState::Normal).rect,
                state: WindowState::Normal,
                topmost: false,
            });
        }
        let frame = |shade| {
            let handle = image::Handle::from_rgba(1, 1, vec![shade, shade, shade, 255]);
            Preview {
                list: handle.clone(),
                layout: handle,
                captured: true,
            }
        };
        let _ = app.capture_previews();
        let first = app.preview_requests[&1].generation;
        let _ = app.update(Message::PreviewReady(1, first, frame(10)));
        let maximized = Some(placement(1920, WindowState::Maximized));
        let _ = app.sync_window(1, maximized);
        let next = app.preview_requests[&1].generation;
        assert_ne!(first, next);
        assert_eq!(app.preview_requests[&2].generation, first);
        let updated = frame(200);
        let _ = app.update(Message::PreviewReady(1, next, updated.clone()));
        let _ = app.update(Message::PreviewReady(1, first, frame(20)));
        assert_eq!(app.previews[&1].list, updated.list);
        assert_eq!(app.previews[&1].layout, updated.layout);
        let _ = app.sync_window(1, maximized);
        assert_eq!(app.preview_requests[&1].generation, next);
        let _ = app.sync_window(1, Some(placement(800, WindowState::Normal)));
        assert_ne!(app.preview_requests[&1].generation, next);
        let _ = app.sync_window(1, None);
        let _ = app.update(Message::PreviewReady(1, next, updated));
        assert!(!app.previews.contains_key(&1));
    }
}

#[derive(Default, Clone)]
struct Drag {
    hwnd: usize,
    // Keep the offset in real pixels so rounding the drawn card cannot shift the window.
    grab: (i32, i32),
    maximized_size: Option<(i32, i32)>,
    // Cursor position where the press started (canvas px).
    start: (f32, f32),
    moved: bool,
    // Last virtual-screen position applied to the real window.
    target: Option<(i32, i32)>,
}

impl Drag {
    fn should_move(&self, x: f32, y: f32) -> bool {
        self.moved || (x - self.start.0).abs() + (y - self.start.1).abs() >= 4.0
    }

    fn grab_in(&self, rect: Rect) -> (i32, i32) {
        let Some((width, height)) = self.maximized_size else {
            return self.grab;
        };
        let (x, y) = self.grab;
        if (0..rect.width()).contains(&x) && (0..rect.height()).contains(&y) {
            return self.grab;
        }
        // Scale from the press each time, so subsequent moves cannot compound rounding.
        let project = |offset: i32, from: i32, to: i32| {
            let scaled = (offset as f64 * to as f64 / from.max(1) as f64).round() as i32;
            scaled.clamp(0, to.max(1) - 1)
        };
        (
            project(x, width, rect.width()),
            project(y, height, rect.height()),
        )
    }
}

/// Layout geometry in canvas coordinates, shifted by the clamped scroll offset.
/// Returns `(geometry, clamped_scroll, max_scroll)`.
fn scrolled_layout(
    screens: &[Screen],
    direction: Direction,
    scroll: i32,
    viewport: Size,
) -> (LayoutGeometry, i32, i32) {
    let dir = match direction {
        Direction::Auto => LayoutDirection::Auto,
        Direction::Portrait => LayoutDirection::Portrait,
    };
    let mut geo = layout_geometry(
        screens,
        Rect {
            left: 0,
            top: 0,
            right: viewport.width as i32,
            bottom: viewport.height as i32,
        },
        dir,
        0,
        0,
    )
    .unwrap_or(LayoutGeometry {
        axis: win32::LayoutAxis::Horizontal,
        screen_real_rects: vec![],
        screen_rects: vec![],
        scales: vec![],
    });
    let content_bottom = geo.screen_rects.iter().map(|r| r.bottom).max().unwrap_or(0);
    let max_scroll = (content_bottom - viewport.height as i32).max(0);
    let clamped = scroll.clamp(0, max_scroll);
    if clamped > 0 {
        for r in &mut geo.screen_rects {
            r.top -= clamped;
            r.bottom -= clamped;
        }
    }
    (geo, clamped, max_scroll)
}

#[derive(Default)]
struct App {
    composing: bool,
    screens: Vec<Screen>,
    windows: Vec<WindowInfo>,
    view: ViewSelector,
    menu: ListMenu,
    selected: Option<usize>,
    drag: Option<Drag>,
    thumb: ThumbnailMode,
    direction: Direction,
    query: String,
    status: String,
    layout_viewport: Size,
    display_scale: f32,
    list_scroll_y: f32,
    layout_scroll: i32,
    manager_topmost: bool,
    manager_window_id: Option<iced::window::Id>,
    previews: HashMap<usize, Preview>,
    preview_requests: HashMap<usize, PreviewRequest>,
    preview_generation: u64,
    preview_revision: u64,
}

impl App {
    fn new(args: &[String]) -> Self {
        let mut app = Self {
            display_scale: 1.0,
            manager_topmost: true,
            ..Self::default()
        };
        if args.iter().any(|arg| arg == "layout") {
            app.view
                .group
                .update(toggle_group::Event::Toggle(ViewMode::Layout));
        }
        app
    }

    fn refresh(&mut self) {
        self.menu.cancel();
        let selected = self.selected_window().map(WindowInfo::target);
        match enumerate_screens() {
            Ok(screens) => {
                self.screens = screens;
                self.windows = enumerate_windows(0, &self.screens);
                self.status.clear();
            }
            Err(error) => {
                self.status = format!("枚举失败: {error}");
                self.screens.clear();
                self.windows.clear();
            }
        }
        self.selected = selected
            .filter(|target| self.windows.iter().any(|win| win.target() == *target))
            .map(|target| target.hwnd);
        self.drag = None;
    }

    fn filtered(&self) -> Vec<&WindowInfo> {
        self.windows
            .iter()
            .filter(|w| window_matches_query(w, &self.query))
            .collect()
    }

    fn capture_previews(&mut self) -> Task<Message> {
        self.request_previews(None)
    }

    fn request_previews(&mut self, target: Option<usize>) -> Task<Message> {
        if self.view.mode() == ViewMode::Layout && self.layout_viewport.width <= 0.0 {
            return Task::none();
        }
        let geometry = (self.view.mode() == ViewMode::Layout).then(|| self.layout_geo().0);
        self.preview_generation += 1;
        let generation = self.preview_generation;
        let mut tasks = Vec::new();
        for win in &self.windows {
            let hwnd = win.hwnd;
            if target.is_some_and(|target| target != hwnd) {
                continue;
            }
            let rect = win.rect;
            let minimized = win.state == win32::WindowState::Minimized;
            let scale = geometry
                .as_ref()
                .and_then(|geo| geo.scales.get(win.screen))
                .map(|scale| scale * self.display_scale);
            let width = if minimized {
                0
            } else {
                preview_width(rect, scale)
            };
            if target.is_none()
                && self
                    .preview_requests
                    .get(&hwnd)
                    .is_some_and(|request| request.width >= width)
            {
                continue;
            }
            self.preview_requests.insert(
                hwnd,
                PreviewRequest {
                    generation,
                    width,
                    upgrade: target.is_none() && self.previews.contains_key(&hwnd),
                },
            );
            tasks.push(Task::perform(
                async move { Preview::capture(hwnd, rect, minimized, width) },
                move |preview| Message::PreviewReady(hwnd, generation, preview),
            ));
        }
        Task::batch(tasks)
    }

    fn sync_window(&mut self, hwnd: usize, placement: Option<WindowPlacement>) -> Task<Message> {
        let Some(index) = self.windows.iter().position(|win| win.hwnd == hwnd) else {
            return Task::none();
        };
        let Some(placement) = placement else {
            let lost_target = self.menu.state.is_open_on(&self.windows[index].target());
            self.menu.cancel();
            self.windows.remove(index);
            self.previews.remove(&hwnd);
            self.preview_requests.remove(&hwnd);
            if self.selected == Some(hwnd) {
                self.selected = None;
            }
            if lost_target {
                self.status = "目标窗口已失效，请重新选择".into();
            }
            return Task::none();
        };
        let screen = placement.screen_index(&self.screens);
        let win = &mut self.windows[index];
        if win.screen != screen {
            self.menu.cancel();
        }
        let changed =
            win.rect != placement.rect || win.state != placement.state || win.screen != screen;
        win.rect = placement.rect;
        win.state = placement.state;
        win.screen = screen;
        win.topmost = placement.topmost;
        if changed && !self.drag.as_ref().is_some_and(|drag| drag.hwnd == hwnd) {
            self.request_previews(Some(hwnd))
        } else {
            Task::none()
        }
    }

    fn selected_window(&self) -> Option<&WindowInfo> {
        self.selected
            .and_then(|sel| self.windows.iter().find(|w| w.hwnd == sel))
    }

    fn layout_geo(&self) -> (LayoutGeometry, i32) {
        let (geo, clamped, _) = scrolled_layout(
            &self.screens,
            self.direction,
            self.layout_scroll,
            self.layout_viewport,
        );
        (geo, clamped)
    }

    fn layout_max_scroll(&self) -> i32 {
        scrolled_layout(
            &self.screens,
            self.direction,
            self.layout_scroll,
            self.layout_viewport,
        )
        .2
    }
}

impl App {
    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Shortcut(key) => return self.handle_shortcut(key, win32::manager_focused()),
            Message::Composing(active) => {
                if active && !self.composing && self.menu.state.is_open() {
                    // Keep the panel visible, but retire pre-composition commands.
                    self.menu.generation += 1;
                }
                self.composing = active;
            }
            Message::Blur => {
                self.composing = false;
                self.menu.cancel();
            }
            Message::SearchSubmitted => {}
            Message::Refresh => {
                self.refresh();
                self.previews.clear();
                self.preview_requests.clear();
                self.preview_revision += 1;
                return self.capture_previews();
            }
            Message::ViewChanged(event) => {
                self.menu.cancel();
                if self.view.group.update(event).is_some() && self.view.mode() == ViewMode::Layout {
                    // Switching away drops the list's scrollable widget state.
                    self.list_scroll_y = 0.0;
                    return self.capture_previews();
                }
            }
            Message::Direction(dir) => {
                self.direction = dir;
                return self.capture_previews();
            }
            Message::ThumbnailMode(mode) => {
                self.menu.cancel();
                self.thumb = mode;
            }
            Message::ListScrolled(y) => {
                // iced also reports the initial viewport and changes in its size.
                if self.list_scroll_y != y {
                    self.list_scroll_y = y;
                    self.menu.cancel();
                }
            }
            Message::LayoutScroll(delta) => {
                self.layout_scroll =
                    (self.layout_scroll + delta).clamp(0, self.layout_max_scroll());
            }
            Message::LayoutResized(size) => {
                self.layout_viewport = size;
                self.layout_scroll = 0;
                return self.capture_previews();
            }
            Message::DisplayScale(scale) => {
                self.display_scale = scale;
                if self.view.mode() == ViewMode::Layout {
                    return self.capture_previews();
                }
            }
            Message::Query(q) => {
                self.menu.cancel();
                self.query = q;
            }
            Message::Select(hwnd) | Message::RightClick(hwnd) => {
                self.menu.cancel();
                self.status.clear();
                self.selected = Some(hwnd);
            }
            Message::Menu(generation, event) => return self.menu_event(generation, event),
            Message::Run(target, command) => return self.run_command(target, command),
            Message::WindowId(id) => {
                self.manager_window_id = id;
                if let Some(id) = id {
                    let icon = iced::window::run(id, |window| {
                        use iced::window::raw_window_handle::RawWindowHandle;
                        if let Ok(RawWindowHandle::Win32(handle)) =
                            window.window_handle().map(|handle| handle.as_raw())
                        {
                            win32::set_manager_icons(handle.hwnd.get() as usize);
                        }
                    });
                    let startup = Task::batch([
                        icon.discard(),
                        iced::window::scale_factor(id).map(Message::DisplayScale),
                    ]);
                    if self.manager_topmost {
                        return Task::batch([
                            startup,
                            iced::window::set_level(id, iced::window::Level::AlwaysOnTop),
                        ]);
                    }
                    return startup;
                }
            }
            Message::WindowSettled(hwnd, placement) => {
                if !self.drag.as_ref().is_some_and(|drag| drag.hwnd == hwnd)
                    && win32::window_placement(hwnd) == placement
                {
                    return self.sync_window(hwnd, placement);
                }
            }
            Message::PreviewReady(hwnd, generation, preview) => {
                let Some(request) = self.preview_requests.get(&hwnd) else {
                    return Task::none();
                };
                if request.generation != generation {
                    return Task::none();
                }
                if !preview.captured
                    && request.upgrade
                    && self.previews.get(&hwnd).is_some_and(|item| item.captured)
                {
                    return Task::none();
                }
                self.previews.insert(hwnd, preview);
                self.preview_revision += 1;
            }
            Message::ToggleManagerTopmost => {
                self.manager_topmost = !self.manager_topmost;
                if let Some(id) = self.manager_window_id {
                    let level = if self.manager_topmost {
                        iced::window::Level::AlwaysOnTop
                    } else {
                        iced::window::Level::Normal
                    };
                    return iced::window::set_level(id, level);
                }
            }
            Message::DragStart(hwnd, cx, cy, vw, vh) => {
                let Some(win) = self.windows.iter().find(|w| w.hwnd == hwnd) else {
                    return Task::none();
                };
                self.status.clear();
                self.selected = Some(hwnd);
                self.layout_viewport = Size::new(vw, vh);
                let (geo, _) = self.layout_geo();
                let (px, py) = geo.screen_point(win.screen, cx, cy);
                self.drag = Some(Drag {
                    hwnd,
                    grab: (px - win.rect.left, py - win.rect.top),
                    maximized_size: (win.state == win32::WindowState::Maximized)
                        .then(|| (win.rect.width(), win.rect.height())),
                    start: (cx, cy),
                    moved: false,
                    target: None,
                });
            }
            Message::DragMove(cx, cy, vw, vh) => {
                return self.drag_move(cx, cy, Size::new(vw, vh), win32::move_window_with);
            }
            Message::DragEnd => {
                if let Some(drag) = self.drag.take() {
                    if let Some((vx, vy)) = drag.target {
                        self.status = format!("已移动到 ({vx}, {vy})");
                        return self.request_previews(Some(drag.hwnd));
                    }
                }
            }
        }
        Task::none()
    }

    fn drag_move(
        &mut self,
        x: f32,
        y: f32,
        viewport: Size,
        move_to: impl FnOnce(usize, &dyn Fn(Rect) -> (i32, i32)) -> std::io::Result<WindowPlacement>,
    ) -> Task<Message> {
        let Some(drag) = self.drag.as_mut() else {
            return Task::none();
        };
        if !drag.should_move(x, y) {
            return Task::none();
        }
        drag.moved = true;
        let drag = drag.clone();
        let hwnd = drag.hwnd;
        self.layout_viewport = viewport;
        let (geo, _) = self.layout_geo();
        // The cursor can be on screen while a maximized window's frame extends past it.
        let Some((_, px, py)) = win32::canvas_to_screen_with_origin(&geo, x, y) else {
            return Task::none();
        };
        match move_to(hwnd, &|rect| {
            let (gx, gy) = drag.grab_in(rect);
            (px - gx, py - gy)
        }) {
            Ok(placement) => {
                if let Some(drag) = self.drag.as_mut() {
                    drag.target = Some((placement.rect.left, placement.rect.top));
                }
                self.sync_window(hwnd, Some(placement))
            }
            Err(error) => {
                let placement = win32::window_placement(hwnd);
                let _ = self.sync_window(hwnd, placement);
                self.drag = None;
                self.status = format!("移动失败: {error}");
                self.request_previews(Some(hwnd))
            }
        }
    }

    fn perform_action(&mut self, hwnd: usize, action: WindowAction) -> Task<Message> {
        let result = apply_window_action(hwnd, action);
        let recapture = result.is_ok()
            && matches!(action, WindowAction::ToggleTopmost | WindowAction::Activate);
        self.status = match result {
            Ok(()) => "操作成功".into(),
            Err(error) => format!("操作失败: {error}"),
        };
        if recapture {
            self.request_previews(Some(hwnd))
        } else {
            Task::none()
        }
    }

    fn view(&self) -> Element<'_, Message> {
        let toolbar = self.toolbar();
        let main: Element<'_, Message> = match self.view.mode() {
            ViewMode::List => self.list_view().into(),
            ViewMode::Layout => self.layout_view().into(),
        };
        let content: Element<'_, Message> = row![main, self.side_panel()]
            .spacing(8)
            .width(Length::Fill)
            .into();
        let status = if self.status.is_empty() {
            text(format!(
                "{} 屏幕 · {} 窗口",
                self.screens.len(),
                self.windows.len()
            ))
        } else {
            text(&self.status)
        };
        let status_bar = container(status).padding(6).width(Length::Fill);
        let view = column![toolbar, content, status_bar].padding(8).spacing(6);
        self.route_input(view.into())
    }

    fn side_panel(&self) -> Element<'_, Message> {
        let Some(win) = self.selected_window() else {
            return container(
                column![
                    text("窗口操作").size(16),
                    text("未选中窗口").size(12),
                    text("点击列表或布局中的窗口卡片").size(11),
                ]
                .spacing(6),
            )
            .padding(10)
            .width(220)
            .height(Length::Fill)
            .style(container::rounded_box)
            .into();
        };
        let mut menu = column![
            text("窗口操作").size(16),
            text(truncate_title(&win.title, 30)).size(13),
            text(&win.program).size(12),
        ]
        .spacing(4);
        let target = win.target();
        for i in 0..self.screens.len() {
            menu = menu.push(
                button(text(format!("移动到屏幕 {}", i + 1)))
                    .on_press(Message::Run(target, Command::MoveToScreen(i)))
                    .width(Length::Fill),
            );
        }
        for (label, command) in ACTIONS {
            menu = menu.push(button(label).on_press(Message::Run(target, command)));
        }
        container(scrollable(menu))
            .padding(10)
            .width(220)
            .height(Length::Fill)
            .style(container::rounded_box)
            .into()
    }

    fn toolbar(&self) -> Element<'_, Message> {
        let view_switch = toggle_group(&self.view.group)
            .variant(toggle_group::Variant::Outline)
            .on_event(Message::ViewChanged);
        let tool = match self.view.mode() {
            ViewMode::List => {
                let (label, next) = match self.thumb {
                    ThumbnailMode::Large => ("大缩略图", ThumbnailMode::Small),
                    ThumbnailMode::Small => ("小缩略图", ThumbnailMode::Compact),
                    ThumbnailMode::Compact => ("紧凑", ThumbnailMode::Large),
                };
                button(label).on_press(Message::ThumbnailMode(next))
            }
            ViewMode::Layout => {
                let (label, next) = match self.direction {
                    Direction::Auto => ("自动", Direction::Portrait),
                    Direction::Portrait => ("竖向", Direction::Auto),
                };
                button(label).on_press(Message::Direction(next))
            }
        };
        let search = text_input("检索窗口...", &self.query)
            .id(shortcuts::SEARCH)
            .on_submit(Message::SearchSubmitted)
            .on_input(Message::Query)
            .padding(4)
            .width(180);
        row![
            view_switch,
            tool,
            search,
            iced::widget::toggler(self.manager_topmost)
                .label("本工具置顶")
                .on_toggle(|_| Message::ToggleManagerTopmost),
            button("刷新").on_press(Message::Refresh),
        ]
        .spacing(6)
        .align_y(Alignment::Center)
        .wrap()
        .into()
    }

    fn list_view(&self) -> Element<'_, Message> {
        scrollable(self.grouped_list())
            .id(shortcuts::LIST)
            .on_scroll(|viewport| Message::ListScrolled(viewport.absolute_offset().y))
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    fn window_groups(&self) -> Vec<(usize, Vec<&WindowInfo>)> {
        let mut groups: Vec<(usize, Vec<&WindowInfo>)> = Vec::new();
        for w in self.filtered() {
            if let Some(g) = groups.iter_mut().find(|(s, _)| *s == w.screen) {
                g.1.push(w);
            } else {
                groups.push((w.screen, vec![w]));
            }
        }
        groups
    }

    fn grouped_list(&self) -> Column<'_, Message> {
        let mut col = column![].spacing(4);
        for (screen, wins) in self.window_groups() {
            let title = self.screen_label(screen);
            col = col.push(text(title).size(18));
            for w in wins {
                col = col.push(container(self.window_card(w)).id(shortcuts::row_id(w.hwnd)));
            }
        }
        col
    }

    fn window_card<'a>(&'a self, win: &'a WindowInfo) -> Element<'a, Message> {
        let thumb_size = match self.thumb {
            ThumbnailMode::Large => (120, 68),
            ThumbnailMode::Small => (80, 46),
            ThumbnailMode::Compact => (48, 30),
        };
        let handle = self
            .previews
            .get(&win.hwnd)
            .map(|preview| &preview.list)
            .unwrap_or_else(|| pending_preview());
        let placeholder = image(handle)
            .width(thumb_size.0)
            .height(thumb_size.1)
            .content_fit(iced::ContentFit::Contain);
        let info = column![
            text(truncate_title(&win.title, 60)).size(15),
            text(&win.program).size(12),
            text(self.window_meta(win)).size(11),
        ]
        .spacing(2);
        let body = row![placeholder, info]
            .spacing(10)
            .align_y(Alignment::Center);
        let selected = self.selected == Some(win.hwnd);
        let card =
            container(body)
                .padding(8)
                .width(Length::Fill)
                .style(move |_theme: &iced::Theme| {
                    let mut style = container::rounded_box(_theme);
                    if selected {
                        style.background = Some(iced::Color::from_rgb(0.80, 0.89, 1.0).into());
                        style.border = iced::Border {
                            color: iced::Color::from_rgb(0.16, 0.45, 0.90),
                            width: 2.0,
                            radius: 4.0.into(),
                        };
                        style.shadow = iced::Shadow {
                            color: iced::Color::from_rgba(0.16, 0.45, 0.90, 0.35),
                            offset: iced::Vector::new(0.0, 1.0),
                            blur_radius: 4.0,
                        };
                    }
                    style
                });
        let area = iced::widget::mouse_area(card).on_press(Message::Select(win.hwnd));
        self.menu.row(win.target(), area.into())
    }

    fn window_meta(&self, win: &WindowInfo) -> String {
        format!(
            "屏幕 {} · {}x{} · {}{}",
            win.screen + 1,
            win.rect.width(),
            win.rect.height(),
            win.state.as_str(),
            if win.topmost { " · 置顶" } else { "" }
        )
    }

    fn screen_label(&self, screen: usize) -> String {
        self.screens
            .get(screen)
            .map(|s| {
                let (w, h) = s.resolution();
                format!(
                    "屏幕 {} · {}x{} · {}%{}",
                    screen + 1,
                    w,
                    h,
                    s.scale_percent(),
                    if s.primary { " · 主屏" } else { "" }
                )
            })
            .unwrap_or_else(|| format!("屏幕 {}", screen + 1))
    }

    fn layout_view(&self) -> Element<'_, Message> {
        canvas(self.layout_canvas())
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    fn layout_canvas(&self) -> LayoutCanvas {
        LayoutCanvas {
            screens: self.screens.clone(),
            windows: self.windows.clone(),
            selected: self.selected,
            query: self.query.clone(),
            direction: self.direction,
            previews: self.previews.clone(),
            preview_revision: self.preview_revision,
            scroll: self.layout_scroll,
            viewport: self.layout_viewport,
            drag: self.drag.clone(),
        }
    }
}

#[derive(Clone)]
struct LayoutCanvas {
    screens: Vec<Screen>,
    windows: Vec<WindowInfo>,
    selected: Option<usize>,
    query: String,
    direction: Direction,
    previews: HashMap<usize, Preview>,
    preview_revision: u64,
    scroll: i32,
    viewport: Size,
    drag: Option<Drag>,
}

impl canvas::Program<Message> for LayoutCanvas {
    type State = LayoutCanvasState;

    fn update(
        &self,
        _state: &mut Self::State,
        event: &iced::Event,
        bounds: Rectangle,
        cursor: iced::mouse::Cursor,
    ) -> Option<canvas::Action<Message>> {
        if (bounds.width, bounds.height) != (self.viewport.width, self.viewport.height) {
            return Some(canvas::Action::publish(Message::LayoutResized(
                bounds.size(),
            )));
        }
        let local = |p: Point| Point::new(p.x - bounds.x, p.y - bounds.y);
        match event {
            iced::Event::Mouse(iced::mouse::Event::ButtonPressed(button)) => {
                if let Some(pos) = cursor.position().map(local) {
                    if let Some(hwnd) = self.hit(pos.x, pos.y, bounds) {
                        let msg = match button {
                            iced::mouse::Button::Right => Message::RightClick(hwnd),
                            _ => {
                                Message::DragStart(hwnd, pos.x, pos.y, bounds.width, bounds.height)
                            }
                        };
                        return Some(canvas::Action::publish(msg).and_capture());
                    }
                }
            }
            iced::Event::Mouse(iced::mouse::Event::CursorMoved { .. }) => {
                if self.drag.is_some() {
                    if let Some(pos) = cursor.position().map(local) {
                        return Some(
                            canvas::Action::publish(Message::DragMove(
                                pos.x,
                                pos.y,
                                bounds.width,
                                bounds.height,
                            ))
                            .and_capture(),
                        );
                    }
                }
            }
            iced::Event::Mouse(iced::mouse::Event::ButtonReleased(_)) => {
                if self.drag.is_some() {
                    return Some(canvas::Action::publish(Message::DragEnd).and_capture());
                }
            }
            iced::Event::Mouse(iced::mouse::Event::WheelScrolled { delta }) => {
                let dy = match delta {
                    iced::mouse::ScrollDelta::Lines { y, .. } => *y * 60.0,
                    iced::mouse::ScrollDelta::Pixels { y, .. } => *y,
                };
                if dy.abs() >= 1.0 {
                    return Some(
                        canvas::Action::publish(Message::LayoutScroll((-dy).round() as i32))
                            .and_capture(),
                    );
                }
            }
            _ => {}
        }
        None
    }

    fn draw(
        &self,
        state: &Self::State,
        renderer: &iced::Renderer,
        _theme: &iced::Theme,
        bounds: Rectangle,
        cursor: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let (geo, clamped_scroll, max_scroll) =
            scrolled_layout(&self.screens, self.direction, self.scroll, bounds.size());
        let version = (
            bounds.width as u32,
            bounds.height as u32,
            geo.axis,
            self.screens.len(),
            self.windows.len(),
            self.selected,
            self.query.clone(),
            self.drag.as_ref().map(|d| (d.hwnd, d.moved)),
            clamped_scroll,
            self.preview_revision,
            self.windows
                .iter()
                .map(|w| {
                    (
                        w.hwnd,
                        w.rect.left,
                        w.rect.top,
                        w.rect.right,
                        w.rect.bottom,
                        w.screen,
                    )
                })
                .collect::<Vec<_>>(),
        );
        let mut version_cell = state.version.borrow_mut();
        let needs_rebuild = version_cell.as_ref() != Some(&version);
        if needs_rebuild {
            state.cache.clear();
            *version_cell = Some(version);
        }
        let draw = |frame: &mut canvas::Frame| {
            for s in &self.screens {
                let idx = self
                    .screens
                    .iter()
                    .position(|x| x.monitor == s.monitor)
                    .unwrap_or(0);
                let rect = geo.screen_rects.get(idx).copied().unwrap_or_default();
                let size = Size::new(
                    (rect.right - rect.left) as f32,
                    (rect.bottom - rect.top) as f32,
                );
                frame.fill_rectangle(
                    Point::new(rect.left as f32, rect.top as f32),
                    size,
                    iced::Color::from_rgb(0.93, 0.95, 0.97),
                );
                frame.stroke_rectangle(
                    Point::new(rect.left as f32, rect.top as f32),
                    size,
                    canvas::Stroke::default()
                        .with_color(iced::Color::from_rgb(0.5, 0.6, 0.75))
                        .with_width(1.5),
                );
                let label = self.screen_label(s);
                frame.fill_text(iced::widget::canvas::Text {
                    content: label,
                    position: Point::new(rect.left as f32 + 4.0, rect.top as f32 + 2.0),
                    size: iced::Pixels(13.0),
                    color: iced::Color::from_rgb(0.25, 0.3, 0.4),
                    ..Default::default()
                });
            }
            for win in self.draw_order() {
                let card = layout_card_rect(win, &geo);
                if card.width() <= 0 || card.height() <= 0 {
                    continue;
                }
                let alpha = layout_dim_alpha(win, &self.query) as f32 / 255.0;
                let is_selected = self.selected == Some(win.hwnd);
                let is_dragging = self
                    .drag
                    .as_ref()
                    .is_some_and(|d| d.hwnd == win.hwnd && d.moved);
                let fill = if is_selected {
                    iced::Color::from_rgba(0.45, 0.68, 0.95, (0.32 * alpha).min(1.0))
                } else {
                    iced::Color::from_rgba(0.98, 0.99, 1.0, (0.85 * alpha).min(1.0))
                };
                let top_left = Point::new(card.left as f32, card.top as f32);
                let size = Size::new(card.width() as f32, card.height() as f32);
                frame.fill_rectangle(top_left, size, fill);
                let handle = self
                    .previews
                    .get(&win.hwnd)
                    .map(|preview| &preview.layout)
                    .unwrap_or_else(|| pending_preview());
                let available =
                    Size::new((size.width - 2.0).max(1.0), (size.height - 2.0).max(1.0));
                let fitted = match handle {
                    image::Handle::Rgba { width, height, .. } => iced::ContentFit::Contain
                        .fit(Size::new(*width as f32, *height as f32), available),
                    _ => available,
                };
                let origin = Point::new(
                    top_left.x + (size.width - fitted.width) / 2.0,
                    top_left.y + (size.height - fitted.height) / 2.0,
                );
                frame.draw_image(
                    Rectangle::new(origin, fitted),
                    canvas::Image::new(handle).opacity(alpha),
                );
                let (stroke_color, stroke_width) = if is_dragging {
                    (iced::Color::from_rgb(0.15, 0.42, 0.90), 2.5)
                } else if is_selected {
                    (iced::Color::from_rgb(0.12, 0.38, 0.88), 2.0)
                } else {
                    (iced::Color::from_rgb(0.40, 0.50, 0.65), 1.0)
                };
                frame.stroke_rectangle(
                    top_left,
                    size,
                    canvas::Stroke::default()
                        .with_color(stroke_color)
                        .with_width(stroke_width),
                );
            }
            if max_scroll > 0 {
                let track_x = bounds.width - 10.0;
                let track_h = bounds.height;
                frame.fill_rectangle(
                    Point::new(track_x, 0.0),
                    Size::new(6.0, track_h),
                    iced::Color::from_rgba(0.2, 0.25, 0.35, 0.12),
                );
                let content_h = track_h + max_scroll as f32;
                let thumb_h = (track_h * track_h / content_h).clamp(30.0, track_h);
                let thumb_y = (track_h - thumb_h) * (clamped_scroll as f32 / max_scroll as f32);
                frame.fill_rectangle(
                    Point::new(track_x, thumb_y),
                    Size::new(6.0, thumb_h),
                    iced::Color::from_rgba(0.30, 0.40, 0.55, 0.75),
                );
            }
        };
        let _ = cursor;
        let geom = state.cache.draw(renderer, bounds.size(), draw);
        vec![geom]
    }
}

#[derive(Default)]
struct LayoutCanvasState {
    cache: canvas::Cache,
    version: std::cell::RefCell<
        Option<(
            u32,
            u32,
            win32::LayoutAxis,
            usize,
            usize,
            Option<usize>,
            String,
            Option<(usize, bool)>,
            i32,
            u64,
            Vec<(usize, i32, i32, i32, i32, usize)>,
        )>,
    >,
}

impl LayoutCanvas {
    fn draw_order(&self) -> Vec<&WindowInfo> {
        let mut ordered = layout_draw_order(&self.windows, &self.query);
        if let Some(selected) = self.selected {
            ordered.sort_by_key(|w| w.hwnd == selected);
        }
        ordered
    }

    fn geo_for(&self, bounds: Rectangle) -> LayoutGeometry {
        scrolled_layout(&self.screens, self.direction, self.scroll, bounds.size()).0
    }

    fn hit(&self, x: f32, y: f32, bounds: Rectangle) -> Option<usize> {
        let geo = self.geo_for(bounds);
        for win in self.draw_order().into_iter().rev() {
            let card = layout_card_rect(win, &geo);
            if x >= card.left as f32
                && x < card.right as f32
                && y >= card.top as f32
                && y < card.bottom as f32
            {
                return Some(win.hwnd);
            }
        }
        None
    }

    fn screen_label(&self, s: &Screen) -> String {
        let (w, h) = s.resolution();
        format!(
            "屏幕{} {}x{} {}%{}",
            self.screens
                .iter()
                .position(|x| x.monitor == s.monitor)
                .unwrap_or(0)
                + 1,
            w,
            h,
            s.scale_percent(),
            if s.primary { "·主" } else { "" }
        )
    }
}

fn main() -> iced::Result {
    // CLI paths (deterministic verification, no GUI needed).
    let args: Vec<String> = std::env::args().skip(1).collect();
    let command = args.first().map(String::as_str);
    if matches!(
        command,
        Some("list" | "move" | "--move-to-screen" | "--window-action" | "thumbs")
    ) {
        win32::attach_parent_console();
    }
    match command {
        Some("list") => {
            match enumerate_screens() {
                Ok(screens) => {
                    println!("screens: {}", screens.len());
                    for (i, s) in screens.iter().enumerate() {
                        let (w, h) = s.resolution();
                        println!(
                            "screen {} {}x{} {}%{}",
                            i + 1,
                            w,
                            h,
                            s.scale_percent(),
                            if s.primary { " primary" } else { "" }
                        );
                    }
                    let windows = enumerate_windows(0, &screens);
                    println!("windows: {}", windows.len());
                    for w in windows {
                        println!(
                            "{:#x}\t{}\t{}\t屏幕 {}\t{}x{}\t{}",
                            w.hwnd,
                            w.program,
                            w.title,
                            w.screen + 1,
                            w.rect.width(),
                            w.rect.height(),
                            w.state.as_str()
                        );
                    }
                }
                Err(error) => {
                    eprintln!("list failed: {error}");
                    std::process::exit(1);
                }
            }
            return Ok(());
        }
        Some("move") => {
            if args.len() < 4 {
                eprintln!("usage: move <hwnd-hex> <x> <y>");
                std::process::exit(2);
            }
            let hwnd =
                usize::from_str_radix(args[1].trim_start_matches("0x"), 16).expect("bad hwnd");
            let x: i32 = args[2].parse().expect("bad x");
            let y: i32 = args[3].parse().expect("bad y");
            match move_window(hwnd, x, y) {
                Ok(WindowPlacement { rect, .. }) => println!(
                    "moved to {},{} size {}x{}",
                    rect.left,
                    rect.top,
                    rect.width(),
                    rect.height()
                ),
                Err(error) => {
                    eprintln!("move failed: {error}");
                    std::process::exit(1);
                }
            }
            return Ok(());
        }
        Some("--move-to-screen") => {
            if args.len() < 3 {
                eprintln!("usage: --move-to-screen <hwnd-hex> <screen-index>");
                std::process::exit(2);
            }
            let hwnd =
                usize::from_str_radix(args[1].trim_start_matches("0x"), 16).expect("bad hwnd");
            let screen: usize = args[2].parse().expect("bad screen index");
            match enumerate_screens() {
                Ok(screens) => match move_window_to_screen(hwnd, screen, &screens) {
                    Ok(rect) => println!(
                        "moved to {},{} size {}x{}",
                        rect.left,
                        rect.top,
                        rect.width(),
                        rect.height()
                    ),
                    Err(error) => {
                        eprintln!("move-to-screen failed: {error}");
                        std::process::exit(1);
                    }
                },
                Err(error) => {
                    eprintln!("screen enumeration failed: {error}");
                    std::process::exit(1);
                }
            }
            return Ok(());
        }
        Some("--window-action") => {
            if args.len() < 3 {
                eprintln!("usage: --window-action <hwnd-hex> <minimize|restore|maximize|toggle-topmost|close|activate>");
                std::process::exit(2);
            }
            let hwnd =
                usize::from_str_radix(args[1].trim_start_matches("0x"), 16).expect("bad hwnd");
            let action = match args[2].as_str() {
                "minimize" => WindowAction::Minimize,
                "restore" => WindowAction::Restore,
                "maximize" => WindowAction::Maximize,
                "toggle-topmost" => WindowAction::ToggleTopmost,
                "close" => WindowAction::Close,
                "activate" => WindowAction::Activate,
                _ => {
                    eprintln!("unknown window action");
                    std::process::exit(2);
                }
            };
            match apply_window_action(hwnd, action) {
                Ok(()) => println!("action done: {}", args[2]),
                Err(error) => {
                    eprintln!("window-action failed: {error}");
                    std::process::exit(1);
                }
            }
            return Ok(());
        }
        Some("thumbs") => {
            let screens = match enumerate_screens() {
                Ok(screens) => screens,
                Err(error) => {
                    eprintln!("list failed: {error}");
                    std::process::exit(1);
                }
            };
            let windows = enumerate_windows(0, &screens);
            println!("windows: {}", windows.len());
            for w in windows {
                match win32::capture_window(w.hwnd, LIST_WIDTH) {
                    Some((cw, ch, pixels)) => {
                        println!(
                            "{:#x}\t{}\t{}\t{}x{}\tcapture {}x{} nonblack {}/{}",
                            w.hwnd,
                            w.program,
                            w.title,
                            w.rect.width(),
                            w.rect.height(),
                            cw,
                            ch,
                            pixels
                                .chunks_exact(4)
                                .step_by(512)
                                .filter(|p| p[0] != 0 || p[1] != 0 || p[2] != 0)
                                .count()
                                * 512,
                            pixels.len() / 4
                        );
                    }
                    None => {
                        println!(
                            "{:#x}\t{}\t{}\t{}x{}\tcapture FAILED",
                            w.hwnd,
                            w.program,
                            w.title,
                            w.rect.width(),
                            w.rect.height()
                        );
                    }
                }
            }
            return Ok(());
        }
        _ => {}
    }

    iced::application(
        move || {
            let mut app = App::new(&args);
            app.refresh();
            let task = iced::Task::batch([
                iced::window::latest().map(Message::WindowId),
                app.capture_previews(),
            ]);
            (app, task)
        },
        App::update,
        App::view,
    )
    .window(iced::window::Settings {
        min_size: Some(Size::new(480.0, 320.0)),
        ..Default::default()
    })
    .centered()
    .subscription(|app| {
        let handles: Vec<_> = app.windows.iter().map(|win| win.hwnd).collect();
        let display = iced::event::listen_with(|event, _, _| match event {
            iced::Event::Window(iced::window::Event::Rescaled(scale)) => {
                Some(Message::DisplayScale(scale))
            }
            _ => None,
        });
        iced::Subscription::batch([
            display,
            shortcuts::subscription(app.menu.state.is_open()),
            iced::Subscription::run_with(handles, |handles| watch_windows(handles)),
        ])
    })
    .window_size(iced::Size::new(1080.0, 760.0))
    .title("window-move · Window Move")
    .level(iced::window::Level::AlwaysOnTop)
    .run()
}
