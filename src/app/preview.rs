mod placeholder;

use super::{App, Message, PrivacyMode, ThumbnailMode, ViewMode};
use crate::ignore::{is_ignored, IgnoreRule};
use crate::model::{Rect, WindowInfo, WindowState, LIST_PREVIEW_WIDTH};
use crate::win32;
use iced::widget::image;
use iced::Task;
pub(super) use placeholder::pushpin;
use placeholder::{fallback_icon, notepad_placeholder, pending_preview, private_preview};
use std::collections::HashMap;
use std::sync::Arc;

pub(super) const PUSHPIN_EDGE: f32 = 16.0;

pub(super) fn fitted_size(handle: &image::Handle, available: iced::Size) -> iced::Size {
    match handle {
        image::Handle::Rgba { width, height, .. } => {
            iced::ContentFit::Contain.fit(iced::Size::new(*width as f32, *height as f32), available)
        }
        _ => available,
    }
}

const MAX_LAYOUT_EDGE: i32 = 1920;

fn preview_width(rect: Rect, layout_scale: Option<f32>) -> i32 {
    let width = rect.width().max(1);
    let Some(scale) = layout_scale else {
        return width.min(LIST_PREVIEW_WIDTH);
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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Source {
    #[default]
    Normal,
    Glass,
    Hidden,
    Icon,
}

impl Source {
    pub(super) fn for_window(self, win: &WindowInfo) -> Self {
        if win.state == WindowState::Minimized {
            Self::Icon
        } else {
            self
        }
    }

    pub(super) fn image(self, preview: Option<&Preview>, view: ViewMode) -> &image::Handle {
        if let Some(frame) = preview.filter(|frame| frame.source == self) {
            return match view {
                ViewMode::List => &frame.list,
                ViewMode::Layout => &frame.layout,
            };
        }
        match self {
            Self::Normal => pending_preview(),
            Self::Glass | Self::Hidden => private_preview(),
            Self::Icon => fallback_icon(),
        }
    }
}

// The same thumbnail tier may cover a different window or aspect ratio
// after a list refresh. Pure translations on one screen can reuse pixels.
#[derive(Clone, Copy, PartialEq, Eq)]
enum PreviewSource {
    Icon(u32),
    Frame {
        pid: u32,
        size: (i32, i32),
        state: WindowState,
        screen: usize,
    },
}

impl PreviewSource {
    fn new(win: &WindowInfo, source: Source) -> Self {
        if source == Source::Icon {
            return Self::Icon(win.pid);
        }
        Self::Frame {
            pid: win.pid,
            size: (win.rect.width(), win.rect.height()),
            state: win.state,
            screen: win.screen,
        }
    }
}

pub(super) struct PreviewRequest {
    pub(super) source: Source,
    pub(super) generation: u64,
    window: PreviewSource,
    active: Arc<()>,
    width: i32,
    upgrade: bool,
}

#[derive(Debug, Clone)]
pub(super) struct Preview {
    pub(super) source: Source,
    pub(super) list: image::Handle,
    pub(super) layout: image::Handle,
    pub(super) captured: bool,
}

impl Preview {
    fn shared(source: Source, handle: image::Handle, captured: bool) -> Self {
        Self {
            source,
            list: handle.clone(),
            layout: handle,
            captured,
        }
    }

    fn capture(
        win: &WindowInfo,
        rules: &[IgnoreRule],
        source: Source,
        width: i32,
        active: impl Fn() -> bool,
    ) -> Self {
        let mode = match source {
            Source::Icon => {
                let icon = win32::window_icon(win.hwnd, width)
                    .map(|pixels| image::Handle::from_rgba(width as u32, width as u32, pixels))
                    .unwrap_or_else(|| fallback_icon().clone());
                return Self::shared(source, icon, false);
            }
            Source::Hidden => return Self::shared(source, private_preview().clone(), false),
            Source::Glass => PrivacyMode::Glass,
            Source::Normal => PrivacyMode::Normal,
        };
        if let Some((width, height, mut pixels)) =
            win32::capture_window(win, rules, mode, width, &active)
        {
            for pixel in pixels.chunks_exact_mut(4) {
                pixel.swap(0, 2);
                if source == Source::Normal {
                    pixel[3] = 255;
                }
            }
            let handle = image::Handle::from_rgba(width, height, pixels);
            return Self::shared(source, handle, true);
        }
        if source == Source::Glass || !active() {
            return Self::shared(source, private_preview().clone(), false);
        }
        let rect = win.rect;
        let icon = win32::window_icon(win.hwnd, win32::ICON_SIZE);
        let list = notepad_placeholder(240, 136, icon.as_deref());
        let layout = {
            let ratio = rect.width().max(1) as f32 / rect.height().max(1) as f32;
            let width = (160.0 * ratio).round().clamp(128.0, 560.0) as usize;
            let height = (width as f32 / ratio).round().clamp(96.0, 384.0) as usize;
            notepad_placeholder(width, height, icon.as_deref())
        };
        Self {
            source,
            list,
            layout,
            captured: false,
        }
    }
}

#[derive(Default)]
pub(super) struct PreviewCache {
    pub(super) frames: HashMap<usize, Preview>,
    pub(super) requests: HashMap<usize, PreviewRequest>,
    pub(super) generation: u64,
    pub(super) revision: u64,
    source: Source,
}

impl PreviewCache {
    pub(super) fn clear(&mut self) {
        self.frames.clear();
        self.requests.clear();
        self.revision += 1;
    }

    pub(super) fn remove(&mut self, hwnd: usize) {
        if self.frames.remove(&hwnd).is_some() {
            self.revision += 1;
        }
        self.requests.remove(&hwnd);
    }

    pub(super) fn retain_windows(&mut self, windows: &[WindowInfo]) {
        let sources: HashMap<_, _> = windows
            .iter()
            .map(|win| {
                (
                    win.hwnd,
                    PreviewSource::new(win, self.source.for_window(win)),
                )
            })
            .collect();
        self.requests
            .retain(|hwnd, request| sources.get(hwnd) == Some(&request.window));
        let before = self.frames.len();
        // Minimized windows use icons even when the rest of the view uses frames.
        self.frames.retain(|hwnd, frame| {
            self.requests
                .get(hwnd)
                .is_some_and(|request| frame.source == request.source)
        });
        if self.frames.len() != before {
            self.revision += 1;
        }
    }

    pub(super) fn accept(&mut self, hwnd: usize, generation: u64, preview: Preview) {
        let Some(request) = self.requests.get(&hwnd) else {
            return;
        };
        if request.generation != generation || request.source != preview.source {
            return;
        }
        if preview.captured && request.source != self.source {
            return;
        }
        if !preview.captured
            && request.upgrade
            && self.frames.get(&hwnd).is_some_and(|item| item.captured)
        {
            return;
        }
        self.frames.insert(hwnd, preview);
        self.revision += 1;
    }
}

impl App {
    pub(super) fn preview_source(&self) -> Source {
        if self.view.mode() == ViewMode::List && self.thumb == ThumbnailMode::Compact {
            return Source::Icon;
        }
        match self.privacy_mode {
            PrivacyMode::Normal => Source::Normal,
            PrivacyMode::Glass => Source::Glass,
            PrivacyMode::Hidden => Source::Hidden,
        }
    }

    pub(super) fn capture_previews(&mut self) -> Task<Message> {
        self.request_previews(None)
    }

    pub(super) fn request_previews(&mut self, target: Option<usize>) -> Task<Message> {
        if self.hidden() {
            return Task::none();
        }
        let default_source = self.preview_source();
        if self.previews.source != default_source {
            // Compact rows and minimized windows share the very same icon request,
            // so a switch to or from Icon can reuse matching frames in place.
            let reuse = self.previews.source == Source::Icon || default_source == Source::Icon;
            if !reuse {
                self.previews.clear();
            }
            self.previews.source = default_source;
            self.previews.retain_windows(&self.windows);
        }
        if self.previews.source == Source::Icon
            && self
                .previews
                .frames
                .values()
                .any(|frame| frame.source != Source::Icon)
        {
            self.previews.clear();
            self.previews.source = Source::Icon;
        }
        if self.view.mode() == ViewMode::Layout && self.layout_viewport.width <= 0.0 {
            return Task::none();
        }
        let geometry = (default_source == Source::Normal && self.view.mode() == ViewMode::Layout)
            .then(|| self.layout_geo().0);
        self.previews.generation += 1;
        let generation = self.previews.generation;
        let mut tasks = Vec::new();
        for win in &self.windows {
            let hwnd = win.hwnd;
            if target.is_some_and(|target| target != hwnd) {
                continue;
            }
            if is_ignored(win, &self.ignore_rules) {
                self.previews.remove(hwnd);
                continue;
            }
            let source = default_source.for_window(win);
            if source == Source::Hidden {
                self.previews.remove(hwnd);
                continue;
            }
            let window = PreviewSource::new(win, source);
            let rect = win.rect;
            let scale = geometry
                .as_ref()
                .and_then(|geo| geo.scales.get(win.screen))
                .map(|scale| scale * self.display_scale);
            let width = match source {
                Source::Icon => (win32::ICON_SIZE as f32 * self.display_scale)
                    .round()
                    .clamp(32., 128.) as i32,
                Source::Normal => preview_width(rect, scale),
                _ => 0,
            };
            if (target.is_none() || source == Source::Icon)
                && self
                    .previews
                    .requests
                    .get(&hwnd)
                    .is_some_and(|request| request.window == window && request.width >= width)
            {
                continue;
            }
            if source == Source::Glass
                || self
                    .previews
                    .requests
                    .get(&hwnd)
                    .is_some_and(|r| r.window != window)
            {
                self.previews.remove(hwnd);
            }
            let request = PreviewRequest {
                source,
                generation,
                window,
                active: Arc::new(()),
                width,
                upgrade: target.is_none() && self.previews.frames.contains_key(&hwnd),
            };
            // Clearing or replacing the request cancels even jobs that have
            // not started on the worker pool yet.
            let ticket = Arc::downgrade(&request.active);
            self.previews.requests.insert(hwnd, request);
            let win = win.clone();
            let rules = self.ignore_rules.clone();
            tasks.push(
                Task::future(async move {
                    let active = || {
                        ticket.strong_count() > 0
                            && if source == Source::Icon {
                                win32::is_managed(&win, &rules)
                            } else {
                                win32::is_current(win.target())
                            }
                    };
                    if !active() {
                        return None;
                    }
                    let frame = Preview::capture(&win, &rules, source, width, active);
                    active().then_some(Message::PreviewReady(hwnd, generation, frame))
                })
                .and_then(Task::done),
            );
        }
        Task::batch(tasks)
    }
}

#[test]
fn failed_upgrade_and_late_result_cannot_replace_a_valid_frame() {
    let mut cache = PreviewCache::default();
    let handle = image::Handle::from_rgba(1, 1, vec![255; 4]);
    let frame = Preview {
        source: Source::Normal,
        list: handle.clone(),
        layout: handle,
        captured: true,
    };
    cache.frames.insert(42, frame.clone());
    cache.requests.insert(
        42,
        PreviewRequest {
            source: Source::Normal,
            window: PreviewSource::Frame {
                pid: 1,
                size: (640, 480),
                state: WindowState::Normal,
                screen: 0,
            },
            active: Arc::new(()),
            generation: 3,
            width: 640,
            upgrade: true,
        },
    );
    cache.accept(
        42,
        3,
        Preview {
            captured: false,
            ..frame.clone()
        },
    );
    assert!(cache.frames[&42].captured);
    assert_eq!(cache.revision, 0);

    cache.clear();
    cache.accept(42, 3, frame);
    assert!(cache.frames.is_empty());
    assert!(cache.requests.is_empty());
    assert_eq!(cache.revision, 1);
}

#[test]
fn privacy_mode_clears_cache_and_rejects_late_previews() {
    use iced::widget::image;

    let mut app = App {
        privacy_mode: PrivacyMode::Hidden,
        ..App::default()
    };
    app.windows.push(crate::model::WindowInfo {
        hwnd: 7,
        pid: 1,
        title: String::new(),
        program: String::new(),
        screen: 0,
        rect: Rect::default(),
        state: WindowState::Normal,
        topmost: false,
    });
    let handle = image::Handle::from_rgba(1, 1, vec![255; 4]);
    app.previews.frames.insert(
        7,
        Preview {
            source: Source::Normal,
            list: handle.clone(),
            layout: handle,
            captured: true,
        },
    );
    let _ = app.capture_previews();
    assert!(app.previews.frames.is_empty());
    assert!(app.previews.requests.is_empty());
    assert_eq!(app.previews.source, Source::Hidden);
    app.previews.accept(
        7,
        1,
        Preview {
            source: Source::Normal,
            list: image::Handle::from_rgba(1, 1, vec![0; 4]),
            layout: image::Handle::from_rgba(1, 1, vec![0; 4]),
            captured: true,
        },
    );
    assert!(app.previews.frames.is_empty());
}
