use super::preview::{
    draw_hidden_card_placeholder, draw_window_placeholder, fitted_size, hidden_preview_title,
    layout_icon_placement, layout_pin_edge, pushpin, Picture, Preview, Source,
};
use super::{App, Drag, Message};
use crate::layout::strip::Strip;
use crate::layout::{
    hit_test, layout_card_rect, layout_card_stroke, layout_dim_alpha, layout_draw_order,
    layout_scrollbar, scrolled_layout, LayoutDirection, LayoutGeometry, LayoutScrollbar,
};
use crate::model::{Rect, Screen, WindowInfo, WindowState, WindowTarget};
use crate::theme::ScrollbarState;
use iced::advanced::{
    graphics::cache::{Cached, Group},
    graphics::geometry::Renderer as _,
    layout, mouse, renderer,
    widget::{tree, Tree},
    Clipboard, Layout, Renderer as _, Shell, Widget,
};
use iced::widget::canvas;
use iced::{Element, Length, Point, Rectangle, Size};
use iced_cube::{context_menu, dropdown_menu};
use std::collections::HashMap;

fn paint_card_stroke(frame: &mut canvas::Frame, card: Rect, color: iced::Color, width: f32) {
    let Some((stroke, stroke_width)) = layout_card_stroke(card, width) else {
        return;
    };
    let half = stroke_width / 2.0;
    let outer = Rectangle {
        x: stroke.x - half,
        y: stroke.y - half,
        width: stroke.width + stroke_width,
        height: stroke.height + stroke_width,
    };
    if stroke_width * 2.0 >= outer.width.min(outer.height) {
        frame.fill_rectangle(outer.position(), outer.size(), color);
        return;
    }
    if stroke_width >= 1.0 {
        frame.stroke_rectangle(
            stroke.position(),
            stroke.size(),
            canvas::Stroke::default()
                .with_color(color)
                .with_width(stroke_width),
        );
        return;
    }

    let band = 1.0_f32.min(outer.width).min(outer.height);
    let coverage = iced::Color {
        a: color.a * stroke_width,
        ..color
    };
    frame.fill_rectangle(outer.position(), Size::new(outer.width, band), coverage);
    frame.fill_rectangle(
        Point::new(outer.x, outer.y + outer.height - band),
        Size::new(outer.width, band),
        coverage,
    );
    let side_height = outer.height - band * 2.0;
    if side_height > 0.0 {
        frame.fill_rectangle(
            Point::new(outer.x, outer.y + band),
            Size::new(band, side_height),
            coverage,
        );
        frame.fill_rectangle(
            Point::new(outer.x + outer.width - band, outer.y + band),
            Size::new(band, side_height),
            coverage,
        );
    }
}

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

    pub(super) fn scroll_layout_to(&mut self, offset: i32) {
        let scroll = offset.clamp(0, self.layout_max_scroll());
        if scroll != self.layout_scroll {
            self.layout_scroll = scroll;
            self.menu.cancel();
        }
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
            Element::new(program),
        ]
        .clip(true);
        for row in rows {
            layers = layers.push(row);
        }
        self.menu.canvas(layers.into())
    }

    pub(super) fn layout_canvas(&self) -> LayoutCanvas {
        let mut windows = self.windows.clone();
        let mut previews = self.previews.frames.clone();
        if let Some(drag) = self
            .drag
            .as_ref()
            .filter(|d| d.moved && !d.list && !d.minimized)
        {
            if let Some(win) = windows.iter_mut().find(|win| win.hwnd == drag.hwnd) {
                let screen = win.screen;
                drag.project(win, &self.screens, self.drag_flight.is_some());
                if win.screen != screen
                    && !self.show_cross_screen_drag_thumbnail
                    && previews.get(&drag.hwnd).is_some_and(|frame| frame.captured)
                {
                    previews.remove(&drag.hwnd);
                }
            }
        }
        LayoutCanvas {
            strips: self.layout_strips(),
            language: self.language,
            screens: self.screens.clone(),
            windows,
            z_order: self.z_order.clone(),
            selected: self.selected,
            selected_set: self.multi_select.selected.handles().collect(),
            foreground: self.foreground,
            query: self.query.clone(),
            direction: self.direction,
            palette: self.palette(),
            previews,
            preview_revision: self.previews.revision,
            source: self.preview_source(),
            scroll: self.layout_scroll,
            scale: self.display_scale,
            viewport: self.layout_viewport,
            drag: self.drag.clone(),
            trace: self.drag_trace.clone(),
            drag_frame: self.drag_frame(),
            menu_generation: self.menu.generation,
        }
    }
}

#[derive(Clone)]
pub(super) struct LayoutCanvas {
    strips: Vec<Strip>,
    language: crate::i18n::Language,
    screens: Vec<Screen>,
    windows: Vec<WindowInfo>,
    z_order: Vec<WindowTarget>,
    selected: Option<usize>,
    selected_set: std::collections::HashSet<usize>,
    foreground: Option<WindowTarget>,
    query: String,
    direction: LayoutDirection,
    palette: crate::theme::ThemePalette,
    previews: HashMap<usize, Preview>,
    preview_revision: u64,
    source: Source,
    scroll: i32,
    scale: f32,
    viewport: Size,
    drag: Option<Drag>,
    trace: crate::drag_trace::Trace,
    drag_frame: Option<std::time::Instant>,
    menu_generation: u64,
}

#[derive(Clone, Copy)]
struct ScrollDrag {
    grab: f32,
    viewport: Size,
    direction: LayoutDirection,
    scale: f32,
}

impl ScrollDrag {
    fn is_current(&self, canvas: &LayoutCanvas, bounds: Rectangle, overflowing: bool) -> bool {
        overflowing
            && self.direction == canvas.direction
            && self.scale == canvas.scale
            && (self.viewport.width, self.viewport.height) == (bounds.width, bounds.height)
    }
}

// Canvas submits every returned geometry to one renderer layer. A single
// input widget with explicit layers keeps each card above the preceding image.
impl Widget<Message, iced::Theme, iced::Renderer> for LayoutCanvas {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<LayoutCanvasState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(LayoutCanvasState::default())
    }

    fn layout(
        &mut self,
        _: &mut Tree,
        _: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        layout::atomic(limits, Length::Fill, Length::Fill)
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &iced::Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _: &iced::Renderer,
        _: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<LayoutCanvasState>();
        if let Some(action) = self.handle_event(state, event, layout.bounds(), cursor) {
            let (message, redraw, status) = action.into_inner();
            shell.request_redraw_at(redraw);
            if let Some(message) = message {
                shell.publish(message);
            }
            if status == iced::event::Status::Captured {
                shell.capture_event();
            }
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &iced::Theme,
        _: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let Some(clip) = bounds.intersection(viewport) else {
            return;
        };
        let state = tree.state.downcast_ref::<LayoutCanvasState>();
        let translation = iced::Vector::new(bounds.x, bounds.y);
        for geometry in self.layers(state, renderer, theme, bounds, cursor) {
            renderer.with_layer(clip, |renderer| {
                renderer.with_translation(translation, |renderer| renderer.draw_geometry(geometry));
            });
        }
        self.trace.drawn();
    }
}

impl LayoutCanvas {
    pub(super) fn handle_event(
        &self,
        state: &mut LayoutCanvasState,
        event: &iced::Event,
        bounds: Rectangle,
        cursor: iced::mouse::Cursor,
    ) -> Option<canvas::Action<Message>> {
        let mut redraw = false;
        if matches!(event, iced::Event::Window(iced::window::Event::Unfocused)) {
            state.pressed = false;
            redraw |= state.scroll_drag.take().is_some();
        }
        if (bounds.width, bounds.height) != (self.viewport.width, self.viewport.height) {
            state.scroll_drag = None;
            state.scroll_hover = false;
            return Some(canvas::Action::publish(Message::LayoutResized(
                bounds.size(),
            )));
        }
        if matches!(
            event,
            iced::Event::Window(iced::window::Event::RedrawRequested(_))
        ) {
            if let Some(input) = self.drag_frame {
                return Some(canvas::Action::publish(Message::DragFrame(input)));
            }
        }
        let (_, _, max_scroll) = scrolled_layout(
            &self.screens,
            &self.windows,
            self.direction,
            self.scroll,
            bounds.width,
            bounds.height,
        );
        let bar = layout_scrollbar(bounds.width, bounds.height, self.scroll, max_scroll);
        if state
            .scroll_drag
            .is_some_and(|drag| !drag.is_current(self, bounds, bar.is_some()))
        {
            state.scroll_drag = None;
            redraw = true;
        }
        let over_scrollbar = |point: Point| {
            self.strip_at(point.x, point.y).is_none() && bar.is_some_and(|bar| bar.hit(point))
        };
        let hovered = cursor.position_in(bounds).is_some_and(over_scrollbar);
        if state.scroll_hover != hovered {
            state.scroll_hover = hovered;
            redraw = true;
        }
        let local = |p: Point| Point::new(p.x - bounds.x, p.y - bounds.y);
        let action = match event {
            iced::Event::Mouse(iced::mouse::Event::ButtonPressed(iced::mouse::Button::Right)) => {
                cursor.position_in(bounds).map(|position| {
                    let event = if over_scrollbar(position) {
                        context_menu::Event::Menu(dropdown_menu::Event::Close)
                    } else {
                        let target = self
                            .hit(position.x, position.y, bounds)
                            .and_then(|hwnd| self.windows.iter().find(|win| win.hwnd == hwnd))
                            .map(WindowInfo::target);
                        match target {
                            Some(target) => context_menu::Event::Open(target, position),
                            None => context_menu::Event::Menu(dropdown_menu::Event::Close),
                        }
                    };
                    canvas::Action::publish(Message::Menu(self.menu_generation, event))
                        .and_capture()
                })
            }
            iced::Event::Mouse(iced::mouse::Event::ButtonPressed(iced::mouse::Button::Left)) => {
                cursor.position_in(bounds).and_then(|position| {
                    if state.scroll_drag.is_some() {
                        return None;
                    }
                    if self.drag.is_none()
                        && !state.pressed
                        && self.strip_at(position.x, position.y).is_none()
                    {
                        if let Some(bar) = bar.filter(|bar| bar.hit(position)) {
                            let grab = bar.grab_at(position);
                            state.scroll_drag = Some(ScrollDrag {
                                grab,
                                viewport: bounds.size(),
                                direction: self.direction,
                                scale: self.scale,
                            });
                            state.pressed = false;
                            let offset = bar.scroll_offset(position.y, grab, self.scroll);
                            return Some(
                                canvas::Action::publish(Message::LayoutScrollTo(offset))
                                    .and_capture(),
                            );
                        }
                    }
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
                    Some(
                        canvas::Action::publish(Message::DragStart(
                            hwnd,
                            position.x,
                            position.y,
                            bounds.width,
                            bounds.height,
                        ))
                        .and_capture(),
                    )
                })
            }
            iced::Event::Mouse(iced::mouse::Event::CursorMoved { position }) => {
                if let Some(drag) = state.scroll_drag {
                    bar.and_then(|bar| {
                        cursor.position().map(local).map(|pos| {
                            let offset = bar.scroll_offset(pos.y, drag.grab, self.scroll);
                            canvas::Action::publish(Message::LayoutScrollTo(offset)).and_capture()
                        })
                    })
                } else if self.drag.is_some() || state.pressed {
                    // iced can pass the final cursor for every event in a batch.
                    // The intermediate positions still determine the drag threshold and gaps.
                    Some(
                        canvas::Action::publish(Message::DragMove(
                            local(*position),
                            bounds.size(),
                            std::time::Instant::now(),
                        ))
                        .and_capture(),
                    )
                } else {
                    None
                }
            }
            iced::Event::Mouse(iced::mouse::Event::ButtonReleased(iced::mouse::Button::Left)) => {
                if state.scroll_drag.take().is_some() {
                    state.pressed = false;
                    Some(canvas::Action::request_redraw().and_capture())
                } else if std::mem::take(&mut state.pressed) || self.drag.is_some() {
                    self.trace.release();
                    let end = cursor
                        .position()
                        .map(local)
                        .map_or(Message::DragEnd, Message::CardReleased);
                    Some(canvas::Action::publish(end).and_capture())
                } else {
                    None
                }
            }
            iced::Event::Mouse(iced::mouse::Event::WheelScrolled { delta }) => {
                cursor.position_in(bounds).and_then(|point| {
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
                    None
                })
            }
            _ => None,
        };
        action.or_else(|| redraw.then(|| canvas::Action::request_redraw()))
    }

    fn layers(
        &self,
        state: &LayoutCanvasState,
        renderer: &iced::Renderer,
        theme: &iced::Theme,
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
        let scrollbar = layout_scrollbar(bounds.width, bounds.height, clamped_scroll, max_scroll);
        let dragging = state
            .scroll_drag
            .is_some_and(|drag| drag.is_current(self, bounds, scrollbar.is_some()));
        let scrollbar_state = scrollbar.map(|bar| {
            if dragging {
                ScrollbarState::Dragged
            } else if cursor
                .position_in(bounds)
                .is_some_and(|point| self.strip_at(point.x, point.y).is_none() && bar.hit(point))
            {
                ScrollbarState::Hovered
            } else {
                ScrollbarState::Active
            }
        });
        let version = self.cache_key(bounds, &geo, scrollbar.zip(scrollbar_state));
        let mut cache = state.cache.borrow_mut();
        if cache.version.as_ref() == Some(&version) {
            return cache.frames.iter().map(Cached::load).collect();
        }
        let _timer = self.trace.timer("canvas_rebuild");
        cache.frames.clear();
        let group = Group::unique();
        let mut push_layer = |draw: &dyn Fn(&mut canvas::Frame)| {
            let mut frame = canvas::Frame::new(renderer, bounds.size());
            draw(&mut frame);
            let mut layer = frame.into_geometry().cache(group, None);
            // All layout labels are single lines. tiny-skia's infinite text
            // height otherwise yields NaN damage after translation, and the
            // centered title's width extends from its anchor into the sidebar.
            for text in std::sync::Arc::make_mut(&mut layer.text) {
                if let iced::advanced::graphics::Text::Cached {
                    bounds,
                    line_height,
                    clip_bounds,
                    ..
                } = text
                {
                    bounds.height = line_height.0;
                    clip_bounds.width = layer.clip_bounds.width;
                }
            }
            cache.frames.push(layer);
        };
        let palette = self.palette;
        push_layer(&|frame| {
            for (idx, s) in self.screens.iter().enumerate() {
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
                let mut label = crate::i18n::screen_label(self.language, idx, s);
                let compact = size.width < 240.;
                if compact {
                    label = label.replace(" · ", " ");
                }
                frame.fill_text(iced::widget::canvas::Text {
                    content: label,
                    position: Point::new(rect.left as f32 + 4.0, rect.top as f32 + 2.0),
                    size: iced::Pixels(if compact { 12. } else { 13. }),
                    color: palette.screen_label,
                    ..Default::default()
                });
            }
        });
        for card in &version.cards {
            push_layer(&|frame| self.paint_card(frame, card));
            // tiny-skia paints primitives before images in the same layer.
            push_layer(&|frame| {
                if card.alpha < 255 {
                    paint_card_stroke(frame, card.rect, palette.dimmed_text, 0.5);
                }
                let (stroke_color, stroke_width) = if card.dragging {
                    (palette.drag_border, 2.5)
                } else if card.selected {
                    (palette.selected_border, 2.0)
                } else {
                    (palette.card_border, 1.0)
                };
                paint_card_stroke(frame, card.rect, stroke_color, stroke_width);
            });
        }
        if let Some(card) = self.foreground_card(&version.cards) {
            push_layer(&|frame| {
                let (stroke_color, stroke_width) = if card.dragging {
                    (palette.drag_border, 2.5)
                } else {
                    (palette.selected_border, 2.0)
                };
                paint_card_stroke(frame, card.rect, stroke_color, stroke_width);
            });
        }
        if let (Some(bar), Some(visual)) = (scrollbar, scrollbar_state) {
            push_layer(&|frame| {
                let (track_color, thumb_color) = crate::theme::scrollbar_colors(theme, visual);
                let radius = iced::border::Radius::from(crate::layout::SCROLLBAR_RADIUS);
                for (rect, color) in [(bar.track, track_color), (bar.thumb, thumb_color)] {
                    let path = canvas::Path::rounded_rectangle(
                        Point::new(rect.x, rect.y),
                        Size::new(rect.width, rect.height),
                        radius,
                    );
                    frame.fill(&path, color);
                }
            });
        }
        cache.version = Some(version);
        cache.frames.iter().map(Cached::load).collect()
    }

    fn paint_card(&self, frame: &mut canvas::Frame, card: &CardKey) {
        let palette = self.palette;
        let alpha = card.alpha as f32 / 255.0;
        let mut fill = if card.selected {
            palette.selected_bg
        } else {
            palette.card_bg
        };
        fill.a *= alpha;
        let top_left = Point::new(card.rect.left as f32, card.rect.top as f32);
        let size = Size::new(card.rect.width() as f32, card.rect.height() as f32);
        frame.fill_rectangle(top_left, size, fill);
        let available = Size::new((size.width - 2.0).max(0.0), (size.height - 2.0).max(0.0));
        match self.source.picture(
            self.previews.get(&card.target.hwnd),
            super::ViewMode::Layout,
        ) {
            Picture::Image(handle) => {
                let fitted = fitted_size(handle, available);
                let preview_size = Size::new(
                    (fitted.width - 1.0).max(0.0),
                    (fitted.height - 1.0).max(0.0),
                );
                if available.width >= 1.0
                    && available.height >= 1.0
                    && preview_size.width >= 1.0
                    && preview_size.height >= 1.0
                {
                    let origin = Point::new(
                        top_left.x + (size.width - fitted.width) / 2.0 + 0.5,
                        top_left.y + (size.height - fitted.height) / 2.0 + 0.5,
                    );
                    let preview = Rectangle::new(origin, preview_size);
                    if self.source == Source::Glass {
                        frame.fill_rectangle(
                            origin,
                            preview_size,
                            iced::Color {
                                a: alpha,
                                ..palette.screen_bg
                            },
                        );
                    }
                    frame.draw_image(preview, canvas::Image::new(handle).opacity(alpha));
                    if card.topmost {
                        let edge = layout_pin_edge(size)
                            .min(preview.width * 0.5)
                            .min(preview.height * 0.5)
                            .max(1.0);
                        frame.draw_svg(
                            Rectangle::new(
                                Point::new(preview.x + preview.width - edge, preview.y),
                                Size::new(edge, edge),
                            ),
                            &pushpin(),
                        );
                    }
                }
            }
            Picture::Placeholder { icon } => {
                if available.width >= 1.0 && available.height >= 1.0 {
                    let placeholder =
                        Rectangle::new(Point::new(top_left.x + 1.0, top_left.y + 1.0), available);
                    if let Some(title) = card.hidden_title.as_deref() {
                        let reserved_right = if card.topmost {
                            layout_pin_edge(size) + 2.0
                        } else {
                            0.0
                        };
                        draw_hidden_card_placeholder(
                            frame,
                            placeholder,
                            self.palette,
                            icon,
                            title,
                            layout_icon_placement(size),
                            self.scale,
                            alpha,
                            reserved_right,
                        );
                    } else {
                        draw_window_placeholder(
                            frame,
                            placeholder,
                            self.palette,
                            icon,
                            layout_icon_placement(size),
                            self.scale,
                            alpha,
                        );
                        // Centered small cards have no spare title bar beside the icon.
                        if let Some(key) = self
                            .source
                            .status(self.previews.get(&card.target.hwnd))
                            .filter(|_| available.width >= 158. && available.height >= 98.)
                        {
                            frame.fill_text(canvas::Text {
                                content: crate::i18n::tr(self.language, key).into(),
                                position: Point::new(placeholder.x + 34., placeholder.y + 5.),
                                size: iced::Pixels(11.),
                                color: iced::Color {
                                    a: alpha,
                                    ..palette.screen_label
                                },
                                ..Default::default()
                            });
                        }
                    }
                    if card.topmost {
                        let edge = layout_pin_edge(size)
                            .min(placeholder.width * 0.5)
                            .min(placeholder.height * 0.5)
                            .max(1.0);
                        frame.draw_svg(
                            Rectangle::new(
                                Point::new(
                                    placeholder.x + placeholder.width - edge - 1.0,
                                    placeholder.y + 1.0,
                                ),
                                Size::new(edge, edge),
                            ),
                            &pushpin(),
                        );
                    }
                }
            }
        }
    }
}

#[derive(PartialEq)]
struct CanvasKey {
    language: crate::i18n::Language,
    size: Size,
    scale: f32,
    screens: Vec<Screen>,
    screen_rects: Vec<Rect>,
    dark: bool,
    scrollbar: Option<(LayoutScrollbar, ScrollbarState)>,
    preview_revision: u64,
    // A projected crossing can omit the image before the real cache is updated.
    drag_thumbnail_visible: bool,
    source: Source,
    foreground: Option<WindowTarget>,
    cards: Vec<CardKey>,
}

#[derive(PartialEq)]
struct CardKey {
    target: WindowTarget,
    rect: Rect,
    alpha: u8,
    selected: bool,
    dragging: bool,
    topmost: bool,
    hidden_title: Option<String>,
}

#[derive(Default)]
pub(super) struct LayoutCanvasState {
    pressed: bool,
    scroll_drag: Option<ScrollDrag>,
    scroll_hover: bool,
    cache: std::cell::RefCell<LayerCache>,
}

#[derive(Default)]
struct LayerCache {
    frames: Vec<<canvas::Geometry as Cached>::Cache>,
    version: Option<CanvasKey>,
}

impl LayoutCanvas {
    fn cache_key(
        &self,
        bounds: Rectangle,
        geo: &LayoutGeometry,
        scrollbar: Option<(LayoutScrollbar, ScrollbarState)>,
    ) -> CanvasKey {
        // Order is part of the key even when the images and positions are identical.
        let mut cards = Vec::new();
        for win in self.draw_order() {
            let rect = layout_card_rect(win, geo);
            if rect.width() <= 0
                || rect.height() <= 0
                || rect.bottom <= 0
                || rect.right <= 0
                || rect.left as f32 >= bounds.width
                || rect.top as f32 >= bounds.height
            {
                continue;
            }
            cards.push(CardKey {
                target: win.target(),
                rect,
                alpha: layout_dim_alpha(win, &self.query),
                selected: self.selected == Some(win.hwnd) || self.selected_set.contains(&win.hwnd),
                dragging: self
                    .drag
                    .as_ref()
                    .is_some_and(|d| d.hwnd == win.hwnd && d.moved),
                topmost: win.topmost,
                hidden_title: (self.source == Source::Hidden)
                    .then(|| hidden_preview_title(win, self.language)),
            });
        }
        CanvasKey {
            language: self.language,
            size: bounds.size(),
            scale: self.scale,
            screens: self.screens.clone(),
            screen_rects: geo.screen_rects.clone(),
            dark: self.palette.screen_bg.r < 0.5,
            scrollbar,
            preview_revision: self.preview_revision,
            drag_thumbnail_visible: self.drag.as_ref().is_some_and(|drag| {
                self.previews
                    .get(&drag.hwnd)
                    .is_some_and(|frame| frame.captured)
            }),
            source: self.source,
            foreground: self.foreground,
            cards,
        }
    }

    fn foreground_card<'a>(&self, cards: &'a [CardKey]) -> Option<&'a CardKey> {
        if self.selected_set.len() > 1 {
            return None;
        }
        let selected = self.selected?;
        let card = cards
            .iter()
            .find(|card| card.target.hwnd == selected && card.selected)?;
        let win = self.windows.iter().find(|win| win.hwnd == selected)?;
        if win.state == WindowState::Minimized || self.foreground != Some(win.target()) {
            return None;
        }
        if self
            .drag
            .as_ref()
            .is_some_and(|drag| drag.moved && drag.hwnd != selected)
        {
            return None;
        }
        Some(card)
    }

    pub(super) fn draw_order(&self) -> Vec<&WindowInfo> {
        layout_draw_order(&self.windows, &self.z_order)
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
        let (geo, _, max_scroll) = scrolled_layout(
            &self.screens,
            &self.windows,
            self.direction,
            self.scroll,
            bounds.width,
            bounds.height,
        );
        if layout_scrollbar(bounds.width, bounds.height, self.scroll, max_scroll)
            .is_some_and(|bar| bar.hit(Point::new(x, y)))
        {
            return None;
        }
        hit_test(&geo, self.draw_order().into_iter(), x, y)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{ViewMode, ViewSelector};
    use crate::settings::{PrivacyMode, ThemeMode};

    #[test]
    fn projected_drag_thumbnail_changes_the_cache_key_even_at_the_same_point() {
        let mut app = crate::app::interaction_tests::layout();
        let mut right = app.screens[0].clone();
        right.monitor = 2;
        right.rect.left = 0;
        right.rect.right = 1000;
        right.primary = false;
        app.screens.push(right);
        app.layout_viewport = Size::new(1040., 600.);
        app.layout_scroll = 0;
        let bounds = Rectangle::with_size(app.layout_viewport);
        let (geo, _) = app.layout_geo();
        let card = layout_card_rect(&app.windows[0], &geo);
        let start = Point::new((card.left + 20) as f32, (card.top + 20) as f32);
        let point = Point::new(start.x + 500., start.y);
        app.previews
            .frames
            .insert(0, crate::app::preview::captured_preview());
        app.drag_start(0, start.x, start.y, app.layout_viewport);
        app.queue_drag(point, app.layout_viewport, std::time::Instant::now());
        let hidden = app.layout_canvas();
        assert_eq!(hidden.windows[0].screen, 1);
        assert!(!hidden.previews.contains_key(&0));
        assert!(app.previews.frames.contains_key(&0));
        app.show_cross_screen_drag_thumbnail = true;
        let shown = app.layout_canvas();
        assert_eq!(shown.windows[0].rect, hidden.windows[0].rect);
        assert!(shown.previews[&0].captured);
        assert!(shown.cache_key(bounds, &geo, None) != hidden.cache_key(bounds, &geo, None));
    }

    #[test]
    fn hidden_title_changes_layout_canvas_cache_key() {
        let bounds = Rectangle::new(Point::ORIGIN, Size::new(720.0, 480.0));
        let mut app = App {
            screens: vec![Screen {
                monitor: 1,
                rect: Rect {
                    left: 0,
                    top: 0,
                    right: 960,
                    bottom: 640,
                },
                primary: true,
                work_rect: None,
                dpi: 96,
            }],
            windows: vec![WindowInfo {
                hwnd: 11,
                pid: 123,
                title: "First hidden title".into(),
                program: "fixture.exe".into(),
                screen: 0,
                rect: Rect {
                    left: 100,
                    top: 100,
                    right: 500,
                    bottom: 400,
                },
                state: WindowState::Normal,
                topmost: false,
            }],
            layout_viewport: bounds.size(),
            privacy_mode: PrivacyMode::Hidden,
            view: ViewSelector::new(
                crate::i18n::Language::En,
                ViewMode::Layout,
                ThemeMode::System,
            ),
            ..App::default()
        };
        let (geo, _, _) = scrolled_layout(
            &app.screens,
            &app.windows,
            app.direction,
            app.layout_scroll,
            bounds.width,
            bounds.height,
        );
        let first = app.layout_canvas().cache_key(bounds, &geo, None);
        app.windows[0].title = "Second hidden title".into();
        let second = app.layout_canvas().cache_key(bounds, &geo, None);
        assert!(first != second);

        app.privacy_mode = PrivacyMode::Normal;
        let normal_first = app.layout_canvas().cache_key(bounds, &geo, None);
        app.windows[0].title = "Third title".into();
        let normal_second = app.layout_canvas().cache_key(bounds, &geo, None);
        assert!(normal_first == normal_second);
    }
}
