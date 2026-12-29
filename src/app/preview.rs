mod placeholder;

use super::{App, Message, ViewMode};
use crate::model::{Rect, WindowState, LIST_PREVIEW_WIDTH};
use crate::win32;
use iced::widget::image;
use iced::Task;
use placeholder::notepad_placeholder;
pub(super) use placeholder::{pending_preview, private_preview, pushpin};
use std::collections::HashMap;
use std::sync::Arc;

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

#[derive(Clone, Copy)]
pub(super) struct PreviewRequest {
    pub(super) generation: u64,
    width: i32,
    upgrade: bool,
}

#[derive(Debug, Clone)]
pub(super) struct Preview {
    pub(super) list: image::Handle,
    pub(super) layout: image::Handle,
    pub(super) captured: bool,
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

#[derive(Default)]
pub(super) struct PreviewCache {
    // Queued captures hold a weak reference to the current cache lifetime.
    lifetime: Arc<()>,
    pub(super) frames: HashMap<usize, Preview>,
    pub(super) requests: HashMap<usize, PreviewRequest>,
    pub(super) generation: u64,
    pub(super) revision: u64,
    pub(super) blocked: bool,
}

impl PreviewCache {
    pub(super) fn clear(&mut self) {
        self.lifetime = Arc::default();
        self.frames.clear();
        self.requests.clear();
        self.revision += 1;
    }

    pub(super) fn remove(&mut self, hwnd: usize) {
        self.frames.remove(&hwnd);
        self.requests.remove(&hwnd);
    }

    pub(super) fn accept(&mut self, hwnd: usize, generation: u64, preview: Preview) {
        if self.blocked {
            return;
        }
        let Some(request) = self.requests.get(&hwnd) else {
            return;
        };
        if request.generation != generation {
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
    pub(super) fn capture_previews(&mut self) -> Task<Message> {
        self.request_previews(None)
    }

    pub(super) fn request_previews(&mut self, target: Option<usize>) -> Task<Message> {
        if self.hidden() {
            return Task::none();
        }
        if self.privacy_mode {
            self.previews.clear();
            self.previews.blocked = true;
            return Task::none();
        }
        self.previews.blocked = false;
        if self.view.mode() == ViewMode::Layout && self.layout_viewport.width <= 0.0 {
            return Task::none();
        }
        let geometry = (self.view.mode() == ViewMode::Layout).then(|| self.layout_geo().0);
        self.previews.generation += 1;
        let generation = self.previews.generation;
        let mut tasks = Vec::new();
        for win in &self.windows {
            let hwnd = win.hwnd;
            if target.is_some_and(|target| target != hwnd) {
                continue;
            }
            let rect = win.rect;
            let minimized = win.state == WindowState::Minimized;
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
                    .previews
                    .requests
                    .get(&hwnd)
                    .is_some_and(|request| request.width >= width)
            {
                continue;
            }
            self.previews.requests.insert(
                hwnd,
                PreviewRequest {
                    generation,
                    width,
                    upgrade: target.is_none() && self.previews.frames.contains_key(&hwnd),
                },
            );
            let lifetime = Arc::downgrade(&self.previews.lifetime);
            tasks.push(
                Task::future(async move {
                    lifetime.upgrade()?;
                    let preview = Preview::capture(hwnd, rect, minimized, width);
                    lifetime.upgrade()?;
                    Some(Message::PreviewReady(hwnd, generation, preview))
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
        list: handle.clone(),
        layout: handle,
        captured: true,
    };
    cache.frames.insert(42, frame.clone());
    cache.requests.insert(
        42,
        PreviewRequest {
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
        privacy_mode: true,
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
            list: handle.clone(),
            layout: handle,
            captured: true,
        },
    );
    let _ = app.capture_previews();
    assert!(app.previews.frames.is_empty());
    assert!(app.previews.requests.is_empty());
    assert!(app.previews.blocked);
    app.previews.accept(
        7,
        1,
        Preview {
            list: image::Handle::from_rgba(1, 1, vec![0; 4]),
            layout: image::Handle::from_rgba(1, 1, vec![0; 4]),
            captured: true,
        },
    );
    assert!(app.previews.frames.is_empty());
}
