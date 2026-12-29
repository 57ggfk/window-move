use super::preview::{fitted_size, pushpin, Preview, Source};
use super::{App, Drag, Message};
use crate::layout::strip::Strip;
use crate::layout::{
    hit_test, layout_card_rect, layout_dim_alpha, layout_draw_order, scrolled_layout, LayoutAxis,
    LayoutDirection, LayoutGeometry,
};
use crate::model::{Rect, Screen, WindowInfo, WindowState};
use iced::widget::canvas;
use iced::{Element, Length, Point, Rectangle, Size};
use iced_cube::{context_menu, dropdown_menu};
use std::collections::HashMap;

impl App {
    pub(super) fn layout_geo(&self) -> (LayoutGeometry, i32) {
        let (geo, clamped, _) = scrolled_layout(
            &self.screens,
            &self.windows,
            self.direction,
            self.layout_scroll,
            self.layout_viewport.width,
            self.layout_viewport.height,
        );
        (geo, clamped)
    }

    pub(super) fn layout_max_scroll(&self) -> i32 {
        scrolled_layout(
            &self.screens,
            &self.windows,
            self.direction,
            self.layout_scroll,
            self.layout_viewport.width,
            self.layout_viewport.height,
        )
        .2
    }

    pub(super) fn layout_view(&self) -> Element<'_, Message> {
        // Clip raster images to the viewport and place the rows above overhanging cards.
        let program = self.layout_canvas();
        let rows: Vec<_> = program
            .strips
            .iter()
            .filter(|strip| {
                strip.bounds.bottom > 0 && strip.bounds.top < self.layout_viewport.height as i32
            })
            .map(|strip| self.strip_view(strip))
            .collect();
        let mut layers = iced::widget::stack![
            iced::widget::Space::new()
                .width(Length::Fill)
                .height(Length::Fill),
            canvas(program).width(Length::Fill).height(Length::Fill),
        ]
        .clip(true);
        for row in rows {
            layers = layers.push(row);
        }
        self.menu.canvas(layers.into())
    }

    pub(super) fn layout_canvas(&self) -> LayoutCanvas {
        LayoutCanvas {
            strips: self.layout_strips(),
            screens: self.screens.clone(),
            windows: self.windows.clone(),
            selected: self.selected,
            selected_set: self.multi_select.selected.handles().collect(),
            query: self.query.clone(),
            direction: self.direction,
            palette: self.palette(),
            previews: self.previews.frames.clone(),
            preview_revision: self.previews.revision,
            source: self.preview_source(),
            scroll: self.layout_scroll,
            viewport: self.layout_viewport,
            drag: self.drag.clone(),
            menu_generation: self.menu.generation,
        }
    }
}

#[derive(Clone)]
pub(super) struct LayoutCanvas {
    strips: Vec<Strip>,
    screens: Vec<Screen>,
    windows: Vec<WindowInfo>,
    selected: Option<usize>,
    selected_set: std::collections::HashSet<usize>,
    query: String,
    direction: LayoutDirection,
    palette: crate::theme::ThemePalette,
    previews: HashMap<usize, Preview>,
    preview_revision: u64,
    source: Source,
    scroll: i32,
    viewport: Size,
    drag: Option<Drag>,
    menu_generation: u64,
}

impl canvas::Program<Message> for LayoutCanvas {
    type State = LayoutCanvasState;

    fn update(
        &self,
        state: &mut Self::State,
        event: &iced::Event,
        bounds: Rectangle,
        cursor: iced::mouse::Cursor,
    ) -> Option<canvas::Action<Message>> {
        if matches!(event, iced::Event::Window(iced::window::Event::Unfocused)) {
            state.pressed = false;
        }
        if (bounds.width, bounds.height) != (self.viewport.width, self.viewport.height) {
            return Some(canvas::Action::publish(Message::LayoutResized(
                bounds.size(),
            )));
        }
        let local = |p: Point| Point::new(p.x - bounds.x, p.y - bounds.y);
        match event {
            iced::Event::Mouse(iced::mouse::Event::ButtonPressed(iced::mouse::Button::Right)) => {
                let position = cursor.position_in(bounds)?;
                let target = self
                    .hit(position.x, position.y, bounds)
                    .and_then(|hwnd| self.windows.iter().find(|win| win.hwnd == hwnd))
                    .map(WindowInfo::target);
                let event = match target {
                    Some(target) => context_menu::Event::Open(target, position),
                    None => context_menu::Event::Menu(dropdown_menu::Event::Close),
                };
                return Some(
                    canvas::Action::publish(Message::Menu(self.menu_generation, event))
                        .and_capture(),
                );
            }
            iced::Event::Mouse(iced::mouse::Event::ButtonPressed(iced::mouse::Button::Left)) => {
                let position = cursor.position_in(bounds)?;
                let hwnd = self.hit(position.x, position.y, bounds)?;
                // A fast click can deliver release before App sees DragStart.
                state.pressed = true;
                if let Some(win) = self
                    .windows
                    .iter()
                    .find(|w| w.hwnd == hwnd && w.state == WindowState::Minimized)
                {
                    return Some(
                        canvas::Action::publish(Message::StripPress(win.target(), position))
                            .and_capture(),
                    );
                }
                return Some(
                    canvas::Action::publish(Message::DragStart(
                        hwnd,
                        position.x,
                        position.y,
                        bounds.width,
                        bounds.height,
                    ))
                    .and_capture(),
                );
            }
            iced::Event::Mouse(iced::mouse::Event::CursorMoved { .. }) => {
                if self.drag.is_some() || state.pressed {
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
            iced::Event::Mouse(iced::mouse::Event::ButtonReleased(iced::mouse::Button::Left)) => {
                if std::mem::take(&mut state.pressed) || self.drag.is_some() {
                    let end = cursor
                        .position()
                        .map(local)
                        .map_or(Message::DragEnd, Message::CardReleased);
                    return Some(canvas::Action::publish(end).and_capture());
                }
            }
            iced::Event::Mouse(iced::mouse::Event::WheelScrolled { delta }) => {
                let point = cursor.position_in(bounds)?;
                let (dx, dy) = match delta {
                    iced::mouse::ScrollDelta::Lines { x, y } => (*x * 60., *y * 60.),
                    iced::mouse::ScrollDelta::Pixels { x, y } => (*x, *y),
                };
                if let Some(row) = self
                    .strip_at(point.x, point.y)
                    .filter(|r| r.overflow > 0 && self.drag.is_none())
                {
                    let motion = if dx.abs() > dy.abs() { dx } else { dy };
                    if motion != 0. {
                        let step = if motion < 0. { 1 } else { -1 };
                        let target = self.screens[row.screen].target();
                        return Some(
                            canvas::Action::publish(Message::StripScroll(target, step))
                                .and_capture(),
                        );
                    }
                }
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
        let (geo, clamped_scroll, max_scroll) = scrolled_layout(
            &self.screens,
            &self.windows,
            self.direction,
            self.scroll,
            bounds.width,
            bounds.height,
        );
        let version = self.cache_key(bounds, geo.axis, clamped_scroll);
        let mut version_cell = state.version.borrow_mut();
        let needs_rebuild = version_cell.as_ref() != Some(&version);
        if needs_rebuild {
            state.cache.clear();
            *version_cell = Some(version);
        }
        let draw = |frame: &mut canvas::Frame| {
            let palette = self.palette;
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
                    palette.screen_bg,
                );
                frame.stroke_rectangle(
                    Point::new(rect.left as f32, rect.top as f32),
                    size,
                    canvas::Stroke::default()
                        .with_color(palette.screen_border)
                        .with_width(1.5),
                );
                if rect.top < 0 || rect.top as f32 + 20. > bounds.height {
                    continue;
                }
                let label = self.screen_label(s);
                frame.fill_text(iced::widget::canvas::Text {
                    content: label,
                    position: Point::new(rect.left as f32 + 4.0, rect.top as f32 + 2.0),
                    size: iced::Pixels(13.0),
                    color: palette.screen_label,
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
                let in_batch = self.selected_set.contains(&win.hwnd);
                let card_bg = palette.card_bg;
                let selected_bg = palette.selected_bg;
                let dimmed_text = palette.dimmed_text;
                let is_dragging = self
                    .drag
                    .as_ref()
                    .is_some_and(|d| d.hwnd == win.hwnd && d.moved);
                let fill = if is_selected || in_batch {
                    iced::Color::from_rgba(
                        selected_bg.r,
                        selected_bg.g,
                        selected_bg.b,
                        (selected_bg.a * alpha).min(1.0),
                    )
                } else {
                    iced::Color::from_rgba(
                        card_bg.r,
                        card_bg.g,
                        card_bg.b,
                        (card_bg.a * alpha).min(1.0),
                    )
                };
                let top_left = Point::new(card.left as f32, card.top as f32);
                let size = Size::new(card.width() as f32, card.height() as f32);
                frame.fill_rectangle(top_left, size, fill);
                let handle = self
                    .source
                    .image(self.previews.get(&win.hwnd), super::ViewMode::Layout);
                let available =
                    Size::new((size.width - 2.0).max(1.0), (size.height - 2.0).max(1.0));
                let fitted = fitted_size(handle, available);
                let origin = Point::new(
                    top_left.x + (size.width - fitted.width) / 2.0,
                    top_left.y + (size.height - fitted.height) / 2.0,
                );
                frame.draw_image(
                    Rectangle::new(origin, fitted),
                    canvas::Image::new(handle).opacity(alpha),
                );
                if win.topmost {
                    let edge = 18_f32.min(fitted.width).min(fitted.height);
                    frame.draw_svg(
                        Rectangle::new(
                            Point::new(origin.x + fitted.width - edge, origin.y),
                            Size::new(edge, edge),
                        ),
                        &pushpin(),
                    );
                }
                if alpha < 1.0 {
                    frame.stroke_rectangle(
                        top_left,
                        size,
                        canvas::Stroke::default()
                            .with_color(dimmed_text)
                            .with_width(0.5),
                    );
                }
                let (stroke_color, stroke_width) = if is_dragging {
                    (palette.drag_border, 2.5)
                } else if is_selected || in_batch {
                    (palette.selected_border, 2.0)
                } else {
                    (palette.card_border, 1.0)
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
                    palette.scroll_track,
                );
                let content_h = track_h + max_scroll as f32;
                let thumb_h = (track_h * track_h / content_h).clamp(30.0_f32.min(track_h), track_h);
                let thumb_y = (track_h - thumb_h) * (clamped_scroll as f32 / max_scroll as f32);
                frame.fill_rectangle(
                    Point::new(track_x, thumb_y),
                    Size::new(6.0, thumb_h),
                    palette.scroll_thumb,
                );
            }
        };
        let _ = cursor;
        let geom = state.cache.draw(renderer, bounds.size(), draw);
        vec![geom]
    }
}

#[derive(PartialEq)]
struct CanvasKey {
    width: u32,
    height: u32,
    axis: LayoutAxis,
    screens: Vec<Screen>,
    window_count: usize,
    dark: bool,
    selected: Option<usize>,
    selected_set: std::collections::HashSet<usize>,
    query: String,
    drag: Option<(usize, bool)>,
    scroll: i32,
    preview_revision: u64,
    source: Source,
    windows: Vec<(usize, Rect, usize, bool, WindowState)>,
}

#[derive(Default)]
pub(super) struct LayoutCanvasState {
    pressed: bool,
    cache: canvas::Cache,
    version: std::cell::RefCell<Option<CanvasKey>>,
}

impl LayoutCanvas {
    fn cache_key(&self, bounds: Rectangle, axis: LayoutAxis, scroll: i32) -> CanvasKey {
        CanvasKey {
            width: bounds.width as u32,
            height: bounds.height as u32,
            axis,
            screens: self.screens.clone(),
            window_count: self.windows.len(),
            dark: self.palette.screen_bg.r < 0.5,
            selected: self.selected,
            selected_set: self.selected_set.clone(),
            query: self.query.clone(),
            drag: self.drag.as_ref().map(|drag| (drag.hwnd, drag.moved)),
            scroll,
            preview_revision: self.preview_revision,
            source: self.source,
            windows: self
                .windows
                .iter()
                .map(|window| {
                    (
                        window.hwnd,
                        window.rect,
                        window.screen,
                        window.topmost,
                        window.state,
                    )
                })
                .collect(),
        }
    }

    pub(super) fn draw_order(&self) -> Vec<&WindowInfo> {
        layout_draw_order(&self.windows, &self.query, self.selected)
    }

    fn strip_at(&self, x: f32, y: f32) -> Option<&Strip> {
        self.strips
            .iter()
            .find(|r| r.bounds.contains(x.floor() as i32, y.floor() as i32))
    }

    pub(super) fn hit(&self, x: f32, y: f32, bounds: Rectangle) -> Option<usize> {
        if let Some(row) = self.strip_at(x, y) {
            return row
                .hit(x.floor() as i32, y.floor() as i32)
                .map(|index| self.windows[index].hwnd);
        }
        let (geo, _, _) = scrolled_layout(
            &self.screens,
            &self.windows,
            self.direction,
            self.scroll,
            bounds.width,
            bounds.height,
        );
        hit_test(&geo, self.draw_order().into_iter(), x, y)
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
