mod placeholder;

use super::{App, Message, PrivacyMode, ThumbnailMode, ViewMode};
use crate::ignore::{is_ignored, IgnoreRule};
use crate::model::{Rect, WindowInfo, WindowState, WindowTarget, LIST_PREVIEW_WIDTH};
use crate::win32;
use iced::widget::image;
use iced::Task;
pub(super) use placeholder::pushpin;
#[cfg(test)]
pub(super) use placeholder::titlebar_height;
pub(super) use placeholder::{
    draw_hidden_card_placeholder, draw_window_placeholder, fallback_icon, over, placeholder_colors,
    IconCanvas, IconPlacement, PlaceholderCanvas,
};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

// Require a full unchanged desktop sample before printing a moving window.
const QUIET_PERIOD: Duration = Duration::from_millis(175);
const REPLACEMENT_LIMIT: Duration = Duration::from_secs(1);

pub(super) fn list_icon_placement(mode: ThumbnailMode) -> IconPlacement {
    IconPlacement::Centered {
        edge: match mode {
            ThumbnailMode::Large => 32.0,
            ThumbnailMode::Small => 24.0,
            ThumbnailMode::Compact => 32.0,
        },
    }
}

pub(super) fn list_pin_edge(mode: ThumbnailMode) -> f32 {
    match mode {
        ThumbnailMode::Large => 18.0,
        ThumbnailMode::Small => 16.0,
        ThumbnailMode::Compact => 10.0,
    }
}

pub(super) fn hidden_preview_title(win: &WindowInfo, language: crate::i18n::Language) -> String {
    let title = win.title.trim();
    if !title.is_empty() {
        return title.to_string();
    }
    let program = win.program.trim();
    if !program.is_empty() {
        return program.to_string();
    }
    crate::i18n::tr(language, "untitled_window").to_owned()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum LayoutCardTier {
    Small,
    Medium,
    Large,
}

pub(super) fn layout_card_tier(size: iced::Size) -> LayoutCardTier {
    if size.width < 160.0 || size.height < 100.0 {
        LayoutCardTier::Small
    } else if size.width >= 280.0 && size.height >= 180.0 {
        LayoutCardTier::Large
    } else {
        LayoutCardTier::Medium
    }
}

pub(super) fn layout_icon_placement(size: iced::Size) -> IconPlacement {
    match layout_card_tier(size) {
        LayoutCardTier::Small => IconPlacement::Centered { edge: 24.0 },
        LayoutCardTier::Medium => IconPlacement::TopLeft {
            edge: 20.0,
            inset: 5.0,
            top: 3.0,
        },
        LayoutCardTier::Large => IconPlacement::TopLeft {
            edge: 24.0,
            inset: 6.0,
            top: 3.0,
        },
    }
}

pub(super) fn layout_pin_edge(size: iced::Size) -> f32 {
    match layout_card_tier(size) {
        LayoutCardTier::Small => 16.0,
        LayoutCardTier::Medium => 20.0,
        LayoutCardTier::Large => 24.0,
    }
}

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

#[derive(Debug, PartialEq)]
pub(super) enum Picture<'a> {
    Image(&'a image::Handle),
    Placeholder { icon: Option<&'a image::Handle> },
}

impl Source {
    pub(super) fn for_window(self, win: &WindowInfo) -> Self {
        if win.state == WindowState::Minimized {
            Self::Icon
        } else {
            self
        }
    }

    // Hidden is a display policy. It shares the icon worker with compact rows
    // while still using the full placeholder with the target window title.
    fn request_source(self) -> Self {
        if self == Self::Hidden {
            Self::Icon
        } else {
            self
        }
    }

    pub(super) fn picture<'a>(self, preview: Option<&'a Preview>, view: ViewMode) -> Picture<'a> {
        let frame = preview.filter(|frame| frame.source == self.request_source());
        match frame {
            Some(frame) if frame.captured && matches!(self, Self::Normal | Self::Glass) => {
                Picture::Image(match view {
                    ViewMode::List => &frame.list,
                    ViewMode::Layout => &frame.layout,
                })
            }
            _ => Picture::Placeholder {
                icon: frame.and_then(|frame| frame.icon.as_ref()),
            },
        }
    }

    pub(super) fn status(self, preview: Option<&Preview>) -> Option<&'static str> {
        match self {
            Self::Normal | Self::Glass
                if preview.is_some_and(|p| p.source == self && !p.captured) =>
            {
                Some("preview_unavailable")
            }
            _ => None,
        }
    }

    pub(super) fn icon<'a>(self, preview: Option<&'a Preview>) -> Option<&'a image::Handle> {
        (self == Self::Icon)
            .then(|| preview.filter(|frame| frame.source == Self::Icon))
            .flatten()
            .and_then(|frame| frame.icon.as_ref())
    }
}

// The same thumbnail tier may cover a different window or aspect ratio
// after a list refresh. Pure translations on one screen can reuse pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RequestKind {
    Frame,
    IconOnly,
}

pub(super) struct PreviewRequest {
    pub(super) source: Source,
    pub(super) generation: u64,
    window: PreviewSource,
    active: Arc<()>,
    width: i32,
    icon_width: i32,
    kind: RequestKind,
    upgrade: bool,
    retire_at: Option<Instant>,
}

#[derive(Debug, Clone)]
pub(super) struct GlassCapture {
    grid: Arc<win32::GlassGrid>,
    blur: u32,
}

#[derive(Debug, Clone)]
pub(super) struct Preview {
    pub(super) source: Source,
    pub(super) list: image::Handle,
    pub(super) layout: image::Handle,
    pub(super) captured: bool,
    pub(super) icon: Option<image::Handle>,
}

impl Preview {
    fn shared(source: Source, handle: image::Handle) -> Self {
        Self {
            source,
            list: handle.clone(),
            layout: handle,
            captured: true,
            icon: None,
        }
    }

    fn icon(source: Source, icon: Option<image::Handle>) -> Self {
        static EMPTY: std::sync::OnceLock<image::Handle> = std::sync::OnceLock::new();
        let empty = EMPTY.get_or_init(|| image::Handle::from_rgba(1, 1, vec![0; 4]));
        Self {
            source,
            list: empty.clone(),
            layout: empty.clone(),
            captured: false,
            icon,
        }
    }

    fn capture(
        win: &WindowInfo,
        rules: &[IgnoreRule],
        source: Source,
        width: i32,
        icon_width: i32,
        blur: u32,
        active: impl Fn() -> bool,
    ) -> (Self, Option<GlassCapture>) {
        let mode = match source {
            Source::Icon | Source::Hidden => {
                return (Self::icon_only(win, source, icon_width), None)
            }
            Source::Glass => PrivacyMode::Glass,
            Source::Normal => PrivacyMode::Normal,
        };
        if source == Source::Glass {
            return match win32::capture_glass_grid(win, rules, &active) {
                Some(grid) => {
                    let frame = Self::from_grid(&grid, blur);
                    (
                        frame,
                        Some(GlassCapture {
                            grid: Arc::new(grid),
                            blur,
                        }),
                    )
                }
                None if active() && win32::is_managed(win, rules) => {
                    (Self::icon_only(win, source, icon_width), None)
                }
                None => (Self::icon(source, None), None),
            };
        }
        if let Some((width, height, mut pixels)) =
            win32::capture_window(win, rules, mode, width, blur, &active)
        {
            for pixel in pixels.chunks_exact_mut(4) {
                pixel.swap(0, 2);
                if source == Source::Normal {
                    pixel[3] = 255;
                }
            }
            let handle = image::Handle::from_rgba(width, height, pixels);
            return (Self::shared(source, handle), None);
        }
        if active() && win32::is_managed(win, rules) {
            (Self::icon_only(win, source, icon_width), None)
        } else {
            (Self::icon(source, None), None)
        }
    }

    /// Filter a stored glass grid at one blur strength.
    fn from_grid(grid: &win32::GlassGrid, blur: u32) -> Self {
        let (width, height, mut pixels) = grid.filter(win32::GlassParams::for_blur(blur));
        for pixel in pixels.chunks_exact_mut(4) {
            pixel.swap(0, 2);
        }
        let handle = image::Handle::from_rgba(width, height, pixels);
        Self::shared(Source::Glass, handle)
    }

    fn icon_only(win: &WindowInfo, source: Source, width: i32) -> Self {
        let icon = win32::window_icon(win.hwnd, width)
            .map(|icon| image::Handle::from_rgba(icon.width, icon.height, icon.pixels));
        Self::icon(source, icon)
    }
}

struct CoveredPreviews {
    _manager: win32::PreviewOcclusion,
    ready_at: Instant,
    jobs: HashMap<usize, Task<Message>>,
}

#[derive(Default)]
pub(super) struct PreviewCache {
    pub(super) frames: HashMap<usize, Preview>,
    /// Averaged glass sources, so the blur slider can re-filter a preview
    /// without printing the window again.
    pub(super) grids: HashMap<usize, Arc<win32::GlassGrid>>,
    pub(super) requests: HashMap<usize, PreviewRequest>,
    pub(super) generation: u64,
    pub(super) revision: u64,
    settling: HashMap<WindowTarget, Instant>,
    covered: Option<CoveredPreviews>,
    pub(super) recheck: Arc<AtomicBool>,
    source: Source,
}

impl PreviewCache {
    // Share one repaint interval across the batch. The original tasks keep
    // their weak tickets, so replacement or cancellation still wins.
    fn wait_for_repaint(&mut self, manager: usize) -> Option<&mut CoveredPreviews> {
        if self.covered.is_none() {
            self.covered = Some(CoveredPreviews {
                _manager: win32::PreviewOcclusion::begin(manager)?,
                ready_at: Instant::now() + QUIET_PERIOD,
                jobs: HashMap::new(),
            });
        }
        self.recheck.store(true, Ordering::Relaxed);
        self.covered.as_mut()
    }

    // Allow one watcher tick for the dispatched jobs to start printing, then
    // restore the style even if a target has stopped answering PrintWindow.
    fn take_repainted(&mut self, now: Instant) -> Task<Message> {
        let Some(pending) = &mut self.covered else {
            return Task::none();
        };
        if pending.jobs.is_empty() {
            self.covered = None;
            return Task::none();
        }
        self.recheck.store(true, Ordering::Relaxed);
        if now < pending.ready_at {
            return Task::none();
        }
        Task::batch(pending.jobs.drain().map(|(_, job)| job))
    }

    pub(super) fn clear(&mut self) {
        self.recheck.store(false, Ordering::Relaxed);
        self.covered = None;
        self.settling.clear();
        self.frames.clear();
        self.grids.clear();
        self.requests.clear();
        self.revision += 1;
    }

    pub(super) fn remove(&mut self, hwnd: usize) {
        if let Some(pending) = &mut self.covered {
            pending.jobs.remove(&hwnd);
        }
        self.settling.retain(|target, _| target.hwnd != hwnd);
        if self.frames.remove(&hwnd).is_some() {
            self.revision += 1;
        }
        self.grids.remove(&hwnd);
        self.requests.remove(&hwnd);
    }

    /// Re-filter every stored glass source at a new blur strength. Returns
    /// whether any preview changed.
    pub(super) fn refilter(&mut self, blur: u32) -> bool {
        let mut changed = false;
        for (hwnd, grid) in &self.grids {
            let Some(frame) = self.frames.get_mut(hwnd) else {
                continue;
            };
            if !frame.captured || frame.source != Source::Glass {
                continue;
            }
            *frame = Preview::from_grid(grid, blur);
            changed = true;
        }
        if changed {
            self.revision += 1;
        }
        changed
    }

    pub(super) fn retain_windows(&mut self, windows: &[WindowInfo]) {
        let sources: HashMap<_, _> = windows
            .iter()
            .map(|win| {
                let source = self.source.for_window(win).request_source();
                (win.hwnd, (source, PreviewSource::new(win, source)))
            })
            .collect();
        self.settling
            .retain(|target, _| windows.iter().any(|w| w.target() == *target));
        self.requests
            .retain(|hwnd, request| sources.get(hwnd) == Some(&(request.source, request.window)));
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

    // Break both the worker ticket and the generation of an already queued reply.
    pub(super) fn defer(
        &mut self,
        win: &WindowInfo,
        rules: &[IgnoreRule],
        now: Instant,
        carry_drag_frame: bool,
    ) {
        let hwnd = win.hwnd;
        let source = self.source.for_window(win).request_source();
        // Transfer only a completed frame. The usual checks below still retire a
        // resized, restored, protected or replaced window and invalidate old jobs.
        if carry_drag_frame && self.frames.get(&hwnd).is_some_and(|frame| frame.captured) {
            if let Some(PreviewSource::Frame { screen, .. }) = self
                .requests
                .get_mut(&hwnd)
                .map(|request| &mut request.window)
            {
                *screen = win.screen;
            }
        }
        let compatible = self
            .requests
            .get(&hwnd)
            .is_some_and(|r| r.source == source && r.window == PreviewSource::new(win, source));
        if !compatible || !win32::may_capture(win, rules) {
            self.remove(hwnd);
        } else if let Some(request) = self
            .requests
            .get_mut(&hwnd)
            .filter(|_| !self.settling.contains_key(&win.target()))
        {
            self.generation += 1;
            request.generation = self.generation;
            request.active = Arc::new(());
            request.retire_at = None;
        }
        self.settling.insert(win.target(), now + QUIET_PERIOD);
        self.recheck.store(true, Ordering::Relaxed);
    }

    pub(super) fn accept(&mut self, hwnd: usize, generation: u64, preview: Preview) -> bool {
        let Some(request) = self.requests.get_mut(&hwnd) else {
            return false;
        };
        if request.generation != generation || request.source != preview.source {
            return false;
        }
        if preview.captured && request.source != self.source {
            return false;
        }
        if !preview.captured
            && request.upgrade
            && self.frames.get(&hwnd).is_some_and(|item| item.captured)
        {
            return false;
        }
        request.retire_at = None;
        self.frames.insert(hwnd, preview);
        self.revision += 1;
        true
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Refresh {
    Automatic,
    Explicit,
    Icons,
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
        self.request_previews_with(None, Refresh::Automatic)
    }

    pub(super) fn request_previews(&mut self, target: Option<usize>) -> Task<Message> {
        self.request_previews_with(target, Refresh::Automatic)
    }

    pub(super) fn refresh_icons(&mut self) -> Task<Message> {
        self.request_previews_with(None, Refresh::Icons)
    }

    pub(super) fn refresh_previews(&mut self) -> Task<Message> {
        if self.preview_source() != Source::Glass {
            self.previews.clear();
        }
        self.request_previews_with(None, Refresh::Explicit)
    }

    pub(super) fn preview_ready(
        &mut self,
        hwnd: usize,
        generation: u64,
        mut frame: Preview,
        glass: Option<GlassCapture>,
    ) -> Task<Message> {
        let Some(request) = self.previews.requests.get(&hwnd) else {
            return Task::none();
        };
        if request.generation != generation || request.source != frame.source {
            return Task::none();
        }
        let Some(win) = self.windows.iter().find(|win| win.hwnd == hwnd) else {
            self.previews.remove(hwnd);
            return Task::none();
        };
        let source = self.preview_source().for_window(win).request_source();
        if source != frame.source
            || request.window != PreviewSource::new(win, source)
            || !win32::is_current(win.target())
            || is_ignored(win, &self.ignore_rules)
        {
            self.previews.remove(hwnd);
            return Task::none();
        }
        if (frame.captured || request.upgrade) && !win32::may_capture(win, &self.ignore_rules) {
            self.previews.remove(hwnd);
            return self.request_previews_with(Some(hwnd), Refresh::Icons);
        }
        if frame.icon.is_some() && !win32::is_managed(win, &self.ignore_rules) {
            self.previews.remove(hwnd);
            return Task::none();
        }
        // The slider may have moved while this capture was in flight.
        if let Some(capture) = &glass {
            if capture.blur != self.glass_blur {
                frame = Preview::from_grid(&capture.grid, self.glass_blur);
            }
        }
        if self.previews.accept(hwnd, generation, frame) {
            match glass {
                Some(capture) => {
                    self.previews.grids.insert(hwnd, capture.grid);
                }
                None => {
                    self.previews.grids.remove(&hwnd);
                }
            }
        }
        Task::none()
    }

    pub(super) fn check_previews(&mut self, now: Instant) -> Task<Message> {
        let mut refresh = Vec::new();
        for win in &self.windows {
            let hwnd = win.hwnd;
            let target = win.target();
            let content_request = self.previews.requests.get(&hwnd).is_some_and(|r| {
                matches!(r.source, Source::Glass | Source::Normal) && r.kind == RequestKind::Frame
            });
            if content_request && !win32::may_capture(win, &self.ignore_rules) {
                self.previews.remove(hwnd);
                refresh.push((hwnd, Refresh::Icons));
                continue;
            }
            if let Some(&due) = self.previews.settling.get(&target) {
                if now < due || self.drag.as_ref().is_some_and(|drag| drag.hwnd == hwnd) {
                    self.previews.recheck.store(true, Ordering::Relaxed);
                    continue;
                }
                self.previews.settling.remove(&target);
                refresh.push((hwnd, Refresh::Automatic));
            } else if let Some(request) = self.previews.requests.get_mut(&hwnd) {
                let Some(deadline) = request.retire_at else {
                    continue;
                };
                if now >= deadline {
                    // A slow PrintWindow may still return a valid replacement.
                    self.previews.frames.remove(&hwnd);
                    self.previews.revision += 1;
                    request.retire_at = None;
                } else {
                    self.previews.recheck.store(true, Ordering::Relaxed);
                }
            }
        }
        let ready = self.previews.take_repainted(now);
        Task::batch(
            std::iter::once(ready).chain(
                refresh
                    .into_iter()
                    .map(|(hwnd, mode)| self.request_previews_with(Some(hwnd), mode)),
            ),
        )
    }

    fn icon_request_width(
        &self,
        win: &WindowInfo,
        source: Source,
        geometry: Option<&crate::layout::LayoutGeometry>,
    ) -> i32 {
        let edge = match source {
            Source::Icon if self.view.mode() == ViewMode::Layout => 22.0,
            Source::Icon => list_icon_placement(self.thumb).edge(),
            Source::Normal | Source::Glass | Source::Hidden => match self.view.mode() {
                ViewMode::List => list_icon_placement(self.thumb).edge(),
                ViewMode::Layout => geometry.map_or(24.0, |geometry| {
                    let card = crate::layout::layout_card_rect(win, geometry);
                    let size =
                        iced::Size::new(card.width().max(0) as f32, card.height().max(0) as f32);
                    layout_icon_placement(size).edge()
                }),
            },
        };
        (edge * self.display_scale).round().clamp(16.0, 128.0) as i32
    }

    fn request_previews_with(&mut self, target: Option<usize>, refresh: Refresh) -> Task<Message> {
        if self.hidden() {
            return Task::none();
        }
        let default_source = self.preview_source();
        if self.previews.source != default_source {
            self.previews.covered = None;
            // Compact rows and minimized windows share the very same icon request,
            // so a switch to or from Icon can reuse matching frames in place.
            let reuse = self.previews.source == Source::Icon || default_source == Source::Icon;
            if !reuse {
                self.previews.clear();
            }
            self.previews.settling.clear();
            self.previews.source = default_source;
            self.previews.retain_windows(&self.windows);
        }
        if self.view.mode() == ViewMode::Layout && self.layout_viewport.width <= 0.0 {
            return Task::none();
        }
        let geometry = (default_source != Source::Icon && self.view.mode() == ViewMode::Layout)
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
            let display = default_source.for_window(win);
            let source = display.request_source();
            let window = PreviewSource::new(win, source);
            // Check glass even on a cache hit. Targeted requests also replace normal frames.
            if (source == Source::Glass || target.is_some())
                && self
                    .previews
                    .frames
                    .get(&hwnd)
                    .is_some_and(|frame| frame.captured)
                && !win32::may_capture(win, &self.ignore_rules)
            {
                self.previews.remove(hwnd);
            }
            if matches!(source, Source::Glass | Source::Normal) {
                if self
                    .drag
                    .as_ref()
                    .is_some_and(|drag| drag.hwnd == hwnd && drag.moved)
                    || (target.is_none()
                        && refresh != Refresh::Explicit
                        && self.previews.settling.contains_key(&win.target()))
                {
                    continue;
                }
                self.previews.settling.remove(&win.target());
            }
            let rect = win.rect;
            let scale = geometry
                .as_ref()
                .and_then(|geo| geo.scales.get(win.screen))
                .map(|scale| scale * self.display_scale);
            let icon_width = self.icon_request_width(win, display, geometry.as_ref());
            let capture_width = match source {
                Source::Icon => icon_width,
                Source::Normal => preview_width(rect, scale),
                Source::Glass | Source::Hidden => 0,
            };
            let failed = matches!(source, Source::Normal | Source::Glass)
                && self
                    .previews
                    .frames
                    .get(&hwnd)
                    .is_some_and(|frame| frame.source == source && !frame.captured);
            let kind = if display == Source::Hidden {
                RequestKind::IconOnly
            } else if refresh == Refresh::Icons {
                if source == Source::Icon {
                    RequestKind::Frame
                } else if failed || target.is_some() {
                    RequestKind::IconOnly
                } else {
                    continue;
                }
            } else if failed && target.is_none() && refresh != Refresh::Explicit {
                RequestKind::IconOnly
            } else {
                RequestKind::Frame
            };
            let width = match kind {
                RequestKind::Frame => capture_width,
                RequestKind::IconOnly => icon_width,
            };
            if (target.is_none() && refresh != Refresh::Explicit)
                || source == Source::Icon
                || kind == RequestKind::IconOnly
            {
                let cached = self.previews.requests.get(&hwnd).is_some_and(|request| {
                    let width_covered = request.width >= width;
                    let icon_covered = match kind {
                        RequestKind::IconOnly => request.icon_width >= icon_width,
                        RequestKind::Frame if source == Source::Icon => width_covered,
                        RequestKind::Frame => {
                            width_covered
                                && (request.icon_width >= icon_width
                                    || self
                                        .previews
                                        .frames
                                        .get(&hwnd)
                                        .is_some_and(|frame| frame.captured))
                        }
                    };
                    request.source == source
                        && request.window == window
                        && request.kind == kind
                        && width_covered
                        && icon_covered
                });
                if cached {
                    continue;
                }
            }
            if self
                .previews
                .requests
                .get(&hwnd)
                .is_none_or(|r| r.source != source || r.window != window)
            {
                self.previews.remove(hwnd);
            }
            let captured = self
                .previews
                .frames
                .get(&hwnd)
                .is_some_and(|frame| frame.captured);
            // A resolution upgrade can retain a normal frame only while capture is allowed.
            let upgrade = source == Source::Normal
                && kind == RequestKind::Frame
                && target.is_none()
                && captured;
            let upgrade = if upgrade && !win32::may_capture(win, &self.ignore_rules) {
                self.previews.remove(hwnd);
                false
            } else {
                upgrade
            };
            let retire_at = if source == Source::Glass && captured {
                self.previews.recheck.store(true, Ordering::Relaxed);
                Some(Instant::now() + REPLACEMENT_LIMIT)
            } else {
                None
            };
            let request = PreviewRequest {
                retire_at,
                source,
                generation,
                window,
                active: Arc::new(()),
                width,
                icon_width,
                kind,
                upgrade,
            };
            // Clearing or replacing the request cancels even jobs that have
            // not started on the worker pool yet.
            let ticket = Arc::downgrade(&request.active);
            self.previews.requests.insert(hwnd, request);
            let win = win.clone();
            let rules = self.ignore_rules.clone();
            let blur = self.glass_blur;
            let covered = kind == RequestKind::Frame
                && matches!(source, Source::Normal | Source::Glass)
                && win32::overlaps_chromium(self.manager_hwnd, &win)
                && win32::may_capture(&win, &rules);
            let task = Task::future(async move {
                let active = || {
                    ticket.strong_count() > 0
                        && if source == Source::Icon || kind == RequestKind::IconOnly {
                            win32::is_managed(&win, &rules)
                        } else {
                            win32::is_current(win.target())
                        }
                };
                if !active() {
                    return None;
                }
                let frame = match kind {
                    RequestKind::Frame => {
                        Preview::capture(&win, &rules, source, width, icon_width, blur, &active)
                    }
                    RequestKind::IconOnly => (Preview::icon_only(&win, source, width), None),
                };
                active().then_some(Message::PreviewReady(hwnd, generation, frame.0, frame.1))
            })
            .and_then(Task::done);
            if covered {
                if let Some(pending) = self.previews.wait_for_repaint(self.manager_hwnd) {
                    pending.jobs.insert(hwnd, task);
                    continue;
                }
            }
            tasks.push(task);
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
        icon: None,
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
            icon_width: 32,
            kind: RequestKind::Frame,
            upgrade: true,
            retire_at: None,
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
            icon: None,
        },
    );
    let _ = app.capture_previews();
    assert!(app.previews.frames.is_empty());
    assert_eq!(app.previews.requests[&7].kind, RequestKind::IconOnly);
    assert_eq!(app.previews.source, Source::Hidden);
    app.previews.accept(
        7,
        1,
        Preview {
            source: Source::Normal,
            list: image::Handle::from_rgba(1, 1, vec![0; 4]),
            layout: image::Handle::from_rgba(1, 1, vec![0; 4]),
            captured: true,
            icon: None,
        },
    );
    assert!(app.previews.frames.is_empty());
}

#[cfg(test)]
fn preview_window(
    hwnd: usize,
    pid: u32,
    rect: Rect,
    state: WindowState,
) -> crate::model::WindowInfo {
    crate::model::WindowInfo {
        hwnd,
        pid,
        title: format!("Fixture {hwnd}"),
        program: "fixture".into(),
        screen: 0,
        rect,
        state,
        topmost: false,
    }
}

#[cfg(test)]
fn preview_test_app(windows: Vec<crate::model::WindowInfo>) -> App {
    App {
        screens: vec![crate::model::Screen {
            monitor: 1,
            rect: Rect {
                left: 0,
                top: 0,
                right: 1600,
                bottom: 1000,
            },
            primary: true,
            work_rect: None,
            dpi: 96,
        }],
        windows,
        ..App::default()
    }
}

#[cfg(test)]
fn completed_request(
    win: &crate::model::WindowInfo,
    source: Source,
    width: i32,
    icon_width: i32,
    generation: u64,
) -> PreviewRequest {
    PreviewRequest {
        source,
        generation,
        window: PreviewSource::new(win, source),
        active: Arc::new(()),
        width,
        icon_width,
        kind: RequestKind::Frame,
        upgrade: false,
        retire_at: None,
    }
}

#[cfg(test)]
fn failed_preview() -> Preview {
    let empty = image::Handle::from_rgba(1, 1, vec![0; 4]);
    let icon = image::Handle::from_rgba(2, 2, vec![255; 16]);
    Preview {
        source: Source::Normal,
        list: empty.clone(),
        layout: empty,
        captured: false,
        icon: Some(icon),
    }
}

#[cfg(test)]
pub(super) fn captured_preview() -> Preview {
    let handle = image::Handle::from_rgba(4, 4, vec![255; 64]);
    Preview {
        source: Source::Normal,
        list: handle.clone(),
        layout: handle,
        captured: true,
        icon: None,
    }
}

#[cfg(test)]
fn icon_preview() -> Preview {
    let icon = image::Handle::from_rgba(2, 2, vec![255; 16]);
    Preview {
        source: Source::Icon,
        list: icon.clone(),
        layout: icon.clone(),
        captured: false,
        icon: Some(icon),
    }
}

#[test]
fn icon_placement_thresholds_match_the_confirmed_mockups() {
    for (mode, edge, pin) in [
        (ThumbnailMode::Large, 32.0, 18.0),
        (ThumbnailMode::Small, 24.0, 16.0),
        (ThumbnailMode::Compact, 32.0, 10.0),
    ] {
        assert_eq!(list_icon_placement(mode), IconPlacement::Centered { edge });
        assert_eq!(list_pin_edge(mode), pin);
    }
    assert_eq!(
        layout_card_tier(iced::Size::new(120.0, 76.0)),
        LayoutCardTier::Small
    );
    assert_eq!(
        layout_card_tier(iced::Size::new(200.0, 126.0)),
        LayoutCardTier::Medium
    );
    assert_eq!(
        layout_card_tier(iced::Size::new(320.0, 200.0)),
        LayoutCardTier::Large
    );
    assert_eq!(
        layout_card_tier(iced::Size::new(159.9, 100.0)),
        LayoutCardTier::Small
    );
    assert_eq!(
        layout_card_tier(iced::Size::new(160.0, 99.9)),
        LayoutCardTier::Small
    );
    assert_eq!(
        layout_card_tier(iced::Size::new(160.0, 100.0)),
        LayoutCardTier::Medium
    );
    assert_eq!(
        layout_card_tier(iced::Size::new(279.9, 180.0)),
        LayoutCardTier::Medium
    );
    assert_eq!(
        layout_card_tier(iced::Size::new(280.0, 179.9)),
        LayoutCardTier::Medium
    );
    assert_eq!(
        layout_card_tier(iced::Size::new(280.0, 180.0)),
        LayoutCardTier::Large
    );
    assert_eq!(
        layout_icon_placement(iced::Size::new(120.0, 76.0)),
        IconPlacement::Centered { edge: 24.0 }
    );
    assert_eq!(
        layout_icon_placement(iced::Size::new(200.0, 126.0)),
        IconPlacement::TopLeft {
            edge: 20.0,
            inset: 5.0,
            top: 3.0,
        }
    );
    assert_eq!(
        layout_icon_placement(iced::Size::new(320.0, 200.0)),
        IconPlacement::TopLeft {
            edge: 24.0,
            inset: 6.0,
            top: 3.0,
        }
    );
    assert_eq!(layout_pin_edge(iced::Size::new(120.0, 76.0)), 16.0);
    assert_eq!(layout_pin_edge(iced::Size::new(200.0, 126.0)), 20.0);
    assert_eq!(layout_pin_edge(iced::Size::new(320.0, 200.0)), 24.0);
}

#[test]
fn icon_request_width_tracks_scale_and_card_tier() {
    let rect = Rect {
        left: 0,
        top: 0,
        right: 640,
        bottom: 400,
    };
    let mut app = preview_test_app(vec![preview_window(11, 101, rect, WindowState::Normal)]);
    let win = app.windows[0].clone();
    for (scale, large, small, compact) in [
        (1.0, 32, 24, 32),
        (1.25, 40, 30, 40),
        (1.5, 48, 36, 48),
        (2.0, 64, 48, 64),
    ] {
        app.display_scale = scale;
        app.thumb = ThumbnailMode::Large;
        assert_eq!(app.icon_request_width(&win, Source::Normal, None), large);
        assert_eq!(app.icon_request_width(&win, Source::Icon, None), large);
        app.thumb = ThumbnailMode::Small;
        assert_eq!(app.icon_request_width(&win, Source::Normal, None), small);
        assert_eq!(app.icon_request_width(&win, Source::Icon, None), small);
        app.thumb = ThumbnailMode::Compact;
        assert_eq!(app.icon_request_width(&win, Source::Icon, None), compact);
    }

    app.thumb = ThumbnailMode::Large;
    app.display_scale = 1.0;
    app.view
        .group
        .update(super::toggle_group::Event::Toggle(ViewMode::Layout));
    app.layout_viewport = iced::Size::new(840.0, 540.0);
    let geometry = app.layout_geo().0;
    for (card_size, edge) in [((240, 152), 24), ((400, 252), 20), ((640, 400), 24)] {
        let card_win = preview_window(
            99,
            999,
            Rect {
                left: 0,
                top: 0,
                right: card_size.0,
                bottom: card_size.1,
            },
            WindowState::Normal,
        );
        let card = crate::layout::layout_card_rect(&card_win, &geometry);
        assert_eq!(
            (card.width(), card.height()),
            (card_size.0 / 2, card_size.1 / 2)
        );
        for scale in [1.0, 1.25, 1.5, 2.0] {
            app.display_scale = scale;
            assert_eq!(
                app.icon_request_width(&card_win, Source::Normal, Some(&geometry)),
                (edge as f32 * scale).round() as i32
            );
        }
    }
    app.display_scale = 2.0;
    assert_eq!(
        app.icon_request_width(&win, Source::Icon, Some(&geometry)),
        44
    );
}

#[test]
fn refresh_icons_only_requests_failed_minimized_and_compact_icons() {
    let rect = Rect {
        left: 0,
        top: 0,
        right: 640,
        bottom: 400,
    };
    let mut app = preview_test_app(vec![
        preview_window(11, 101, rect, WindowState::Normal),
        preview_window(22, 102, rect, WindowState::Normal),
        preview_window(33, 103, rect, WindowState::Minimized),
    ]);
    app.thumb = ThumbnailMode::Large;
    app.display_scale = 1.0;
    for win in &app.windows {
        let source = Source::Normal.for_window(win);
        let (width, icon_width) = if source == Source::Icon {
            (32, 32)
        } else {
            (preview_width(win.rect, None), 32)
        };
        app.previews.requests.insert(
            win.hwnd,
            completed_request(win, source, width, icon_width, 7),
        );
    }
    app.previews.frames.insert(11, failed_preview());
    app.previews.frames.insert(22, captured_preview());
    app.previews.frames.insert(33, icon_preview());

    let work = app.update(Message::DisplayScale(1.5));
    assert!(work.units() > 0);
    let failed = &app.previews.requests[&11];
    assert_eq!(failed.kind, RequestKind::IconOnly);
    assert_eq!(failed.source, Source::Normal);
    assert_eq!((failed.width, failed.icon_width), (48, 48));
    let captured = &app.previews.requests[&22];
    assert_eq!(captured.kind, RequestKind::Frame);
    assert_eq!(captured.generation, 7);
    assert_eq!(captured.width, preview_width(rect, None));
    let minimized = &app.previews.requests[&33];
    assert_eq!(minimized.kind, RequestKind::Frame);
    assert_eq!(minimized.source, Source::Icon);
    assert_eq!(minimized.window, PreviewSource::Icon(103));
    assert_eq!((minimized.width, minimized.icon_width), (48, 48));

    let generation = failed.generation;
    let repeat = app.capture_previews();
    assert_eq!(repeat.units(), 0);
    assert_eq!(app.previews.requests[&11].generation, generation);
    assert_eq!(app.previews.requests[&11].kind, RequestKind::IconOnly);

    app.thumb = ThumbnailMode::Compact;
    app.previews.source = Source::Icon;
    for win in &app.windows {
        app.previews
            .requests
            .insert(win.hwnd, completed_request(win, Source::Icon, 48, 48, 9));
        app.previews.frames.insert(win.hwnd, icon_preview());
    }
    let compact = app.update(Message::DisplayScale(2.0));
    assert!(compact.units() > 0);
    for win in &app.windows {
        let request = &app.previews.requests[&win.hwnd];
        assert_eq!(request.source, Source::Icon);
        assert_eq!(request.kind, RequestKind::Frame);
        assert_eq!(request.window, PreviewSource::Icon(win.pid));
        assert_eq!((request.width, request.icon_width), (64, 64));
    }
}

#[test]
fn layout_scale_refreshes_captured_frames_and_keeps_failed_icons_only() {
    let small = Rect {
        left: 0,
        top: 0,
        right: 240,
        bottom: 152,
    };
    let large = Rect {
        left: 0,
        top: 0,
        right: 1280,
        bottom: 800,
    };
    let mut app = preview_test_app(vec![
        preview_window(11, 101, small, WindowState::Normal),
        preview_window(22, 102, large, WindowState::Normal),
    ]);
    app.view
        .group
        .update(super::toggle_group::Event::Toggle(ViewMode::Layout));
    app.layout_viewport = iced::Size::new(840.0, 540.0);
    app.display_scale = 1.0;
    let geometry = app.layout_geo().0;
    let scale = geometry.scales[0];
    app.previews.requests.insert(
        11,
        completed_request(
            &app.windows[0],
            Source::Normal,
            preview_width(small, Some(scale)),
            24,
            3,
        ),
    );
    app.previews.requests.insert(
        22,
        completed_request(
            &app.windows[1],
            Source::Normal,
            preview_width(large, Some(scale)),
            24,
            3,
        ),
    );
    app.previews.frames.insert(11, failed_preview());
    app.previews.frames.insert(22, captured_preview());

    let work = app.update(Message::DisplayScale(2.0));
    assert!(work.units() > 0);
    let failed = &app.previews.requests[&11];
    assert_eq!(failed.kind, RequestKind::IconOnly);
    assert_eq!(failed.source, Source::Normal);
    assert_eq!((failed.width, failed.icon_width), (48, 48));
    let captured = &app.previews.requests[&22];
    assert_eq!(captured.kind, RequestKind::Frame);
    assert_eq!(captured.source, Source::Normal);
    assert_eq!(captured.width, preview_width(large, Some(scale * 2.0)));
    assert!(captured.width > preview_width(large, Some(scale)));
}

#[test]
fn picture_selection_separates_waiting_failure_icons_and_private_frames() {
    let empty = image::Handle::from_rgba(1, 1, vec![0; 4]);
    let icon = image::Handle::from_rgba(2, 2, vec![255; 16]);
    assert_eq!(
        Source::Normal.picture(None, ViewMode::List),
        Picture::Placeholder { icon: None }
    );
    assert_eq!(
        Source::Normal.picture(None, ViewMode::Layout),
        Picture::Placeholder { icon: None }
    );
    let failed = Preview {
        source: Source::Normal,
        list: empty.clone(),
        layout: empty.clone(),
        captured: false,
        icon: Some(icon.clone()),
    };
    for view in [ViewMode::List, ViewMode::Layout] {
        assert_eq!(
            Source::Normal.picture(Some(&failed), view),
            Picture::Placeholder { icon: Some(&icon) }
        );
    }
    let captured = Preview {
        source: Source::Normal,
        list: image::Handle::from_rgba(4, 4, vec![255; 64]),
        layout: image::Handle::from_rgba(4, 4, vec![255; 64]),
        captured: true,
        icon: None,
    };
    assert_eq!(
        Source::Normal.picture(Some(&captured), ViewMode::List),
        Picture::Image(&captured.list)
    );
    assert_eq!(
        Source::Normal.picture(Some(&captured), ViewMode::Layout),
        Picture::Image(&captured.layout)
    );
    assert_eq!(
        Source::Icon.picture(Some(&captured), ViewMode::List),
        Picture::Placeholder { icon: None }
    );
    assert_eq!(
        Source::Icon.picture(Some(&failed), ViewMode::List),
        Picture::Placeholder { icon: None }
    );
    let icon_frame = Preview {
        source: Source::Icon,
        list: empty.clone(),
        layout: empty,
        captured: false,
        icon: Some(icon.clone()),
    };
    assert_eq!(
        Source::Icon.picture(Some(&icon_frame), ViewMode::List),
        Picture::Placeholder { icon: Some(&icon) }
    );
    assert_eq!(Source::Icon.icon(Some(&icon_frame)), Some(&icon));
    assert_eq!(Source::Icon.icon(Some(&captured)), None);
    assert_eq!(Source::Normal.icon(Some(&icon_frame)), None);
    for source in [Source::Glass, Source::Hidden] {
        for view in [ViewMode::List, ViewMode::Layout] {
            assert_eq!(
                source.picture(Some(&captured), view),
                Picture::Placeholder { icon: None }
            );
            let fallback = Preview {
                source: source.request_source(),
                ..failed.clone()
            };
            assert_eq!(
                source.picture(Some(&fallback), view),
                Picture::Placeholder { icon: Some(&icon) }
            );
            let frame = Preview {
                source,
                ..captured.clone()
            };
            assert_eq!(
                matches!(source.picture(Some(&frame), view), Picture::Image(_)),
                source == Source::Glass
            );
        }
    }
}

#[test]
fn hidden_preview_title_prefers_real_title_then_program_then_localized_fallback() {
    let rect = Rect {
        right: 800,
        bottom: 500,
        ..Rect::default()
    };
    let mut win = preview_window(70, 7, rect, WindowState::Normal);
    win.title = "  Quarterly report  ".into();
    assert_eq!(
        hidden_preview_title(&win, crate::i18n::Language::En),
        "Quarterly report"
    );
    win.title = "   ".into();
    win.program = "  editor.exe  ".into();
    assert_eq!(
        hidden_preview_title(&win, crate::i18n::Language::En),
        "editor.exe"
    );
    win.program.clear();
    for language in [
        crate::i18n::Language::ZhCn,
        crate::i18n::Language::ZhTw,
        crate::i18n::Language::En,
    ] {
        assert_eq!(
            hidden_preview_title(&win, language),
            crate::i18n::tr(language, "untitled_window")
        );
    }
}

#[test]
fn glass_rejects_wrong_identity_geometry_and_failed_replacements() {
    let rect = Rect {
        right: 800,
        bottom: 500,
        ..Rect::default()
    };
    let win = preview_window(70, 7, rect, WindowState::Normal);
    for change in ["pid", "size", "state", "screen", "failure"] {
        let mut current = win.clone();
        let mut cache = PreviewCache {
            source: Source::Glass,
            ..PreviewCache::default()
        };
        let request = completed_request(&win, Source::Glass, 0, 32, 5);
        let frame = Preview {
            source: Source::Glass,
            ..captured_preview()
        };
        cache.requests.insert(win.hwnd, request);
        assert!(cache.accept(win.hwnd, 5, frame.clone()));
        match change {
            "pid" => current.pid += 1,
            "size" => current.rect.right += 1,
            "state" => current.state = WindowState::Maximized,
            "screen" => current.screen += 1,
            _ => {
                let replacement = completed_request(&win, Source::Glass, 0, 32, 6);
                cache.requests.insert(win.hwnd, replacement);
                assert!(cache.accept(win.hwnd, 6, Preview::icon(Source::Glass, None)));
            }
        }
        cache.retain_windows(&[current]);
        assert!(!cache.accept(win.hwnd, 5, frame));
        assert_eq!(
            Source::Glass.picture(cache.frames.get(&win.hwnd), ViewMode::Layout),
            Picture::Placeholder { icon: None },
            "{change}"
        );
    }
}

#[test]
fn local_maximize_and_restore_defer_targeted_refresh_and_reject_stale_frames() {
    use std::time::{Duration, Instant};

    let rect = Rect {
        left: 80,
        top: 80,
        right: 800,
        bottom: 560,
    };
    let maximized = Rect {
        left: 0,
        top: 0,
        right: 1600,
        bottom: 1000,
    };
    let mut app = preview_test_app(vec![preview_window(11, 1, rect, WindowState::Normal)]);
    let _ = app.capture_previews();
    let first_target = app.previews.requests[&11].generation;
    assert!(app.previews.accept(11, first_target, captured_preview()));

    let work = app.sync_window(
        11,
        Some(crate::model::WindowPlacement {
            rect: maximized,
            monitor: 1,
            state: WindowState::Maximized,
            topmost: false,
        }),
    );
    assert_eq!(work.units(), 0);
    assert!(!app.previews.frames.contains_key(&11));
    assert!(!app.previews.requests.contains_key(&11));
    assert!(app.previews.settling.contains_key(&app.windows[0].target()));
    assert!(!app.previews.accept(11, first_target, captured_preview()));
    assert_eq!(app.check_previews(Instant::now()).units(), 0);

    let work = app.check_previews(Instant::now() + Duration::from_secs(2));
    assert!(work.units() > 0);
    let request = &app.previews.requests[&11];
    assert_ne!(request.generation, first_target);
    assert_eq!(request.source, Source::Normal);
    assert_eq!(
        request.window,
        PreviewSource::Frame {
            pid: 1,
            size: (1600, 1000),
            state: WindowState::Maximized,
            screen: 0,
        }
    );
    let maximized_generation = request.generation;
    assert!(app
        .previews
        .accept(11, maximized_generation, captured_preview()));

    let work = app.sync_window(
        11,
        Some(crate::model::WindowPlacement {
            rect,
            monitor: 1,
            state: WindowState::Normal,
            topmost: false,
        }),
    );
    assert_eq!(work.units(), 0);
    assert!(!app.previews.frames.contains_key(&11));
    assert!(!app.previews.requests.contains_key(&11));
    assert!(!app
        .previews
        .accept(11, maximized_generation, captured_preview()));
    let work = app.check_previews(Instant::now() + Duration::from_secs(2));
    assert!(work.units() > 0);
    let request = &app.previews.requests[&11];
    assert_ne!(request.generation, maximized_generation);
    assert_eq!(
        request.window,
        PreviewSource::Frame {
            pid: 1,
            size: (720, 480),
            state: WindowState::Normal,
            screen: 0,
        }
    );
}

#[test]
fn maximize_defer_leaves_sibling_frames_and_generation_untouched() {
    let rect = Rect {
        left: 80,
        top: 80,
        right: 800,
        bottom: 560,
    };
    let maximized = Rect {
        left: 0,
        top: 0,
        right: 1600,
        bottom: 1000,
    };
    let mut app = preview_test_app(vec![
        preview_window(11, 1, rect, WindowState::Normal),
        preview_window(22, 2, rect, WindowState::Normal),
    ]);
    let _ = app.capture_previews();
    let first_target = app.previews.requests[&11].generation;
    let first_other = app.previews.requests[&22].generation;
    assert!(app.previews.accept(11, first_target, captured_preview()));
    assert!(app.previews.accept(22, first_other, captured_preview()));

    let work = app.sync_window(
        11,
        Some(crate::model::WindowPlacement {
            rect: maximized,
            monitor: 1,
            state: WindowState::Maximized,
            topmost: false,
        }),
    );
    assert_eq!(work.units(), 0);
    assert!(!app.previews.frames.contains_key(&11));
    assert!(!app.previews.requests.contains_key(&11));
    assert!(app.previews.frames.contains_key(&22));
    assert_eq!(app.previews.requests[&22].generation, first_other);
    assert!(!app.previews.accept(11, first_target, captured_preview()));
    assert_eq!(app.previews.settling.len(), 1);
    assert!(app.previews.settling.contains_key(&app.windows[0].target()));
    assert!(app.previews.recheck.load(Ordering::Relaxed));
}

#[test]
fn topmost_toggle_does_not_defer_or_request_previews() {
    let rect = Rect {
        right: 800,
        bottom: 560,
        ..Rect::default()
    };
    let mut app = preview_test_app(vec![preview_window(11, 1, rect, WindowState::Normal)]);
    let _ = app.capture_previews();
    let generation = app.previews.requests[&11].generation;
    assert!(app.previews.accept(11, generation, captured_preview()));
    let work = app.sync_window(
        11,
        Some(crate::model::WindowPlacement {
            rect,
            monitor: 1,
            state: WindowState::Normal,
            topmost: true,
        }),
    );
    assert_eq!(work.units(), 0);
    assert!(app.previews.frames.contains_key(&11));
    assert_eq!(app.previews.requests[&11].generation, generation);
    assert!(app.previews.settling.is_empty());
}

#[test]
fn hidden_privacy_maximize_and_restore_stay_on_icon_requests() {
    let rect = Rect {
        left: 80,
        top: 80,
        right: 800,
        bottom: 560,
    };
    let maximized = Rect {
        left: 0,
        top: 0,
        right: 1600,
        bottom: 1000,
    };
    let mut app = preview_test_app(vec![preview_window(11, 1, rect, WindowState::Normal)]);
    app.privacy_mode = PrivacyMode::Hidden;
    let _ = app.capture_previews();
    let generation = app.previews.requests[&11].generation;
    assert_eq!(app.previews.requests[&11].source, Source::Icon);
    assert_eq!(app.previews.requests[&11].kind, RequestKind::IconOnly);
    assert!(app.previews.accept(11, generation, icon_preview()));

    let work = app.sync_window(
        11,
        Some(crate::model::WindowPlacement {
            rect: maximized,
            monitor: 1,
            state: WindowState::Maximized,
            topmost: false,
        }),
    );
    assert_eq!(work.units(), 0);
    assert!(app.previews.frames.contains_key(&11));
    assert_eq!(app.previews.requests[&11].generation, generation);
    assert_eq!(app.previews.requests[&11].source, Source::Icon);
    assert_eq!(app.previews.requests[&11].kind, RequestKind::IconOnly);
    assert!(app.previews.settling.is_empty());

    let work = app.sync_window(
        11,
        Some(crate::model::WindowPlacement {
            rect,
            monitor: 1,
            state: WindowState::Normal,
            topmost: false,
        }),
    );
    assert_eq!(work.units(), 0);
    assert!(app.previews.frames.contains_key(&11));
    assert_eq!(app.previews.requests[&11].generation, generation);
    assert_eq!(app.previews.requests[&11].source, Source::Icon);
    assert!(app.previews.settling.is_empty());
}

#[test]
fn glass_maximize_and_restore_defer_targeted_refresh_and_reject_stale_frames() {
    use std::time::{Duration, Instant};

    let rect = Rect {
        left: 80,
        top: 80,
        right: 800,
        bottom: 560,
    };
    let maximized = Rect {
        left: 0,
        top: 0,
        right: 1600,
        bottom: 1000,
    };
    let mut app = preview_test_app(vec![preview_window(11, 1, rect, WindowState::Normal)]);
    app.privacy_mode = PrivacyMode::Glass;
    let _ = app.capture_previews();
    let first_generation = app.previews.requests[&11].generation;
    let first = Preview {
        source: Source::Glass,
        ..captured_preview()
    };
    assert_eq!(app.previews.requests[&11].source, Source::Glass);
    assert_eq!(app.previews.requests[&11].kind, RequestKind::Frame);
    assert!(app.previews.accept(11, first_generation, first.clone()));

    let work = app.sync_window(
        11,
        Some(crate::model::WindowPlacement {
            rect: maximized,
            monitor: 1,
            state: WindowState::Maximized,
            topmost: false,
        }),
    );
    assert_eq!(work.units(), 0);
    assert!(!app.previews.frames.contains_key(&11));
    assert!(!app.previews.requests.contains_key(&11));
    assert!(app.previews.settling.contains_key(&app.windows[0].target()));
    assert!(!app.previews.accept(11, first_generation, first.clone()));
    assert_eq!(app.check_previews(Instant::now()).units(), 0);

    let work = app.check_previews(Instant::now() + Duration::from_secs(2));
    assert!(work.units() > 0);
    let request = &app.previews.requests[&11];
    assert_eq!(request.source, Source::Glass);
    assert_eq!(request.kind, RequestKind::Frame);
    assert_ne!(request.generation, first_generation);
    assert_eq!(
        request.window,
        PreviewSource::Frame {
            pid: 1,
            size: (1600, 1000),
            state: WindowState::Maximized,
            screen: 0,
        }
    );
    let maximized_generation = request.generation;
    assert!(!app.previews.accept(11, first_generation, first.clone()));
    assert!(app.previews.accept(11, maximized_generation, first.clone()));

    let work = app.sync_window(
        11,
        Some(crate::model::WindowPlacement {
            rect,
            monitor: 1,
            state: WindowState::Normal,
            topmost: false,
        }),
    );
    assert_eq!(work.units(), 0);
    assert!(!app.previews.frames.contains_key(&11));
    assert!(!app.previews.requests.contains_key(&11));
    assert!(!app.previews.accept(11, maximized_generation, first.clone()));
    let work = app.check_previews(Instant::now() + Duration::from_secs(2));
    assert!(work.units() > 0);
    let request = &app.previews.requests[&11];
    assert_eq!(request.source, Source::Glass);
    assert_eq!(request.kind, RequestKind::Frame);
    assert_ne!(request.generation, maximized_generation);
    assert_eq!(
        request.window,
        PreviewSource::Frame {
            pid: 1,
            size: (720, 480),
            state: WindowState::Normal,
            screen: 0,
        }
    );
}

#[test]
fn minimized_restore_defers_capture_and_drops_late_icon_or_content_frames() {
    use std::time::{Duration, Instant};

    let rect = Rect {
        left: 80,
        top: 80,
        right: 800,
        bottom: 560,
    };
    let mut app = preview_test_app(vec![preview_window(11, 1, rect, WindowState::Normal)]);
    let _ = app.capture_previews();
    let normal_generation = app.previews.requests[&11].generation;
    assert!(app
        .previews
        .accept(11, normal_generation, captured_preview()));

    let minimized = app.sync_window(
        11,
        Some(crate::model::WindowPlacement {
            rect,
            monitor: 1,
            state: WindowState::Minimized,
            topmost: false,
        }),
    );
    assert!(minimized.units() > 0);
    assert!(!app.previews.frames.contains_key(&11));
    assert_eq!(app.previews.requests[&11].source, Source::Icon);
    let icon_generation = app.previews.requests[&11].generation;
    assert!(!app
        .previews
        .accept(11, normal_generation, captured_preview()));
    assert!(app.previews.accept(11, icon_generation, icon_preview()));

    let restored = app.sync_window(
        11,
        Some(crate::model::WindowPlacement {
            rect,
            monitor: 1,
            state: WindowState::Normal,
            topmost: false,
        }),
    );
    assert_eq!(restored.units(), 0);
    assert!(!app.previews.frames.contains_key(&11));
    assert!(!app.previews.requests.contains_key(&11));
    assert!(app.previews.settling.contains_key(&app.windows[0].target()));
    assert!(!app.previews.accept(11, icon_generation, icon_preview()));
    let work = app.check_previews(Instant::now() + Duration::from_secs(2));
    assert!(work.units() > 0);
    assert_eq!(app.previews.requests[&11].source, Source::Normal);
    assert_eq!(
        app.previews.requests[&11].window,
        PreviewSource::Frame {
            pid: 1,
            size: (720, 480),
            state: WindowState::Normal,
            screen: 0,
        }
    );
}

#[test]
fn cross_screen_move_refreshes_only_the_target_without_waiting() {
    let rect = Rect {
        left: 80,
        top: 80,
        right: 800,
        bottom: 560,
    };
    let shifted = Rect {
        left: 1680,
        top: 80,
        right: 2400,
        bottom: 560,
    };
    let mut app = preview_test_app(vec![
        preview_window(11, 1, rect, WindowState::Normal),
        preview_window(22, 2, rect, WindowState::Normal),
    ]);
    app.screens.push(crate::model::Screen {
        monitor: 2,
        rect: Rect {
            left: 1600,
            top: 0,
            right: 3200,
            bottom: 1000,
        },
        primary: false,
        work_rect: None,
        dpi: 96,
    });
    let _ = app.capture_previews();
    let previous_target = app.previews.requests[&11].generation;
    let other = app.previews.requests[&22].generation;
    assert!(app.previews.accept(11, previous_target, captured_preview()));
    assert!(app.previews.accept(22, other, captured_preview()));

    let work = app.sync_window(
        11,
        Some(crate::model::WindowPlacement {
            rect: shifted,
            monitor: 2,
            state: WindowState::Normal,
            topmost: false,
        }),
    );
    assert!(work.units() > 0);
    assert!(!app.previews.frames.contains_key(&11));
    let moved = &app.previews.requests[&11];
    assert_ne!(moved.generation, previous_target);
    assert_eq!(
        moved.window,
        PreviewSource::Frame {
            pid: 1,
            size: (720, 480),
            state: WindowState::Normal,
            screen: 1,
        }
    );
    let moved_generation = moved.generation;
    assert_eq!(app.previews.requests[&22].generation, other);
    assert!(!app.previews.accept(11, previous_target, captured_preview()));
    assert!(app
        .previews
        .accept(11, moved_generation, captured_preview()));

    let maximized = Rect {
        left: 1600,
        top: 0,
        right: 3200,
        bottom: 1000,
    };
    let work = app.sync_window(
        11,
        Some(crate::model::WindowPlacement {
            rect: maximized,
            monitor: 2,
            state: WindowState::Maximized,
            topmost: false,
        }),
    );
    assert_eq!(work.units(), 0);
    assert!(!app.previews.frames.contains_key(&11));
    assert!(!app.previews.requests.contains_key(&11));
    assert_eq!(app.previews.settling.len(), 1);
    assert_eq!(app.previews.requests[&22].generation, other);
}

#[test]
fn blur_slider_refilters_cached_glass_sources_without_printing() {
    let grid = win32::GlassGrid {
        width: 8,
        height: 8,
        // A left blue half and a right red half in BGRA.
        pixels: (0..64)
            .flat_map(|index| {
                let x = index % 8;
                if x < 4 {
                    [200u8, 40, 20, 255]
                } else {
                    [20, 40, 200, 255]
                }
            })
            .collect(),
    };
    let mut cache = PreviewCache {
        source: Source::Glass,
        ..PreviewCache::default()
    };
    let mut frame = captured_preview();
    frame.source = Source::Glass;
    cache.frames.insert(11, frame);
    cache.grids.insert(11, std::sync::Arc::new(grid));
    let revision = cache.revision;

    assert!(cache.refilter(win32::GLASS_BLUR_MIN));
    let clear = cache.frames[&11].list.clone();
    assert!(
        cache.revision > revision,
        "refilter did not bump the revision"
    );
    assert!(cache.refilter(win32::GLASS_BLUR_MAX));
    let private = cache.frames[&11].list.clone();
    assert_ne!(clear, private, "the slider did not change the preview");
    assert_eq!(cache.frames[&11].list, cache.frames[&11].layout);
    assert!(cache.refilter(win32::GLASS_BLUR_MIN));
    let bytes = |handle: &image::Handle| match handle {
        image::Handle::Rgba { pixels, .. } => pixels.clone(),
        _ => panic!("expected an in-memory glass frame"),
    };
    assert_ne!(bytes(&clear), bytes(&private));
    assert_eq!(bytes(&clear), bytes(&cache.frames[&11].list));

    // A window without a stored source cannot be re-filtered.
    let mut other = PreviewCache::default();
    other.frames.insert(22, captured_preview());
    assert!(!other.refilter(win32::GLASS_BLUR_DEFAULT));
    assert!(other.grids.is_empty());
    // Removing a window drops its source as well.
    cache.remove(11);
    assert!(cache.grids.is_empty());
}
