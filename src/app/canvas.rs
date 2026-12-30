use super::preview::{
    draw_window_placeholder, fitted_size, layout_icon_placement, layout_pin_edge, pushpin, Picture,
    Preview, Source,
};
use super::{App, Drag, Message};
use crate::layout::strip::Strip;
use crate::layout::{
    hit_test, layout_card_rect, layout_card_stroke, layout_dim_alpha, layout_draw_order,
    layout_scrollbar, scrolled_layout, LayoutAxis, LayoutDirection, LayoutGeometry,
};
use crate::model::{Rect, Screen, WindowInfo, WindowState};
use crate::theme::ScrollbarState;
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
            language: self.language,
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
            scale: self.display_scale,
            viewport: self.layout_viewport,
            drag: self.drag.clone(),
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
    selected: Option<usize>,
    selected_set: std::collections::HashSet<usize>,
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

impl canvas::Program<Message> for LayoutCanvas {
    type State = LayoutCanvasState;

    fn update(
        &self,
        state: &mut Self::State,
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
            iced::Event::Mouse(iced::mouse::Event::CursorMoved { .. }) => {
                if let Some(drag) = state.scroll_drag {
                    bar.and_then(|bar| {
                        cursor.position().map(local).map(|pos| {
                            let offset = bar.scroll_offset(pos.y, drag.grab, self.scroll);
                            canvas::Action::publish(Message::LayoutScrollTo(offset)).and_capture()
                        })
                    })
                } else if self.drag.is_some() || state.pressed {
                    cursor.position().map(local).map(|pos| {
                        canvas::Action::publish(Message::DragMove(
                            pos.x,
                            pos.y,
                            bounds.width,
                            bounds.height,
                        ))
                        .and_capture()
                    })
                } else {
                    None
                }
            }
            iced::Event::Mouse(iced::mouse::Event::ButtonReleased(iced::mouse::Button::Left)) => {
                if state.scroll_drag.take().is_some() {
                    state.pressed = false;
                    Some(canvas::Action::request_redraw().and_capture())
                } else if std::mem::take(&mut state.pressed) || self.drag.is_some() {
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

    fn draw(
        &self,
        state: &Self::State,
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
        let version = self.cache_key(bounds, geo.axis, clamped_scroll, scrollbar_state);
        let mut version_cell = state.version.borrow_mut();
        let needs_rebuild = version_cell.as_ref() != Some(&version);
        if needs_rebuild {
            state.cache.clear();
            *version_cell = Some(version);
        }
        let draw = |frame: &mut canvas::Frame| {
            let palette = self.palette;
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
                let available =
                    Size::new((size.width - 2.0).max(0.0), (size.height - 2.0).max(0.0));
                match self
                    .source
                    .picture(self.previews.get(&win.hwnd), super::ViewMode::Layout)
                {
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
                            frame.draw_image(preview, canvas::Image::new(handle).opacity(alpha));
                            if win.topmost {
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
                            let placeholder = Rectangle::new(
                                Point::new(top_left.x + 1.0, top_left.y + 1.0),
                                available,
                            );
                            draw_window_placeholder(
                                &mut *frame,
                                placeholder,
                                self.palette,
                                icon,
                                layout_icon_placement(size),
                                self.scale,
                                alpha,
                            );
                            if win.topmost {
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
                if alpha < 1.0 {
                    paint_card_stroke(frame, card, dimmed_text, 0.5);
                }
                let (stroke_color, stroke_width) = if is_dragging {
                    (palette.drag_border, 2.5)
                } else if is_selected || in_batch {
                    (palette.selected_border, 2.0)
                } else {
                    (palette.card_border, 1.0)
                };
                paint_card_stroke(frame, card, stroke_color, stroke_width);
            }
            if let (Some(bar), Some(visual)) = (scrollbar, scrollbar_state) {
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
            }
        };
        let geom = state.cache.draw(renderer, bounds.size(), draw);
        vec![geom]
    }
}

#[derive(PartialEq)]
struct CanvasKey {
    language: crate::i18n::Language,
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
    scrollbar: Option<ScrollbarState>,
    preview_revision: u64,
    source: Source,
    windows: Vec<(usize, Rect, usize, bool, WindowState)>,
}

#[derive(Default)]
pub(super) struct LayoutCanvasState {
    pressed: bool,
    scroll_drag: Option<ScrollDrag>,
    scroll_hover: bool,
    cache: canvas::Cache,
    version: std::cell::RefCell<Option<CanvasKey>>,
}

impl LayoutCanvas {
    fn cache_key(
        &self,
        bounds: Rectangle,
        axis: LayoutAxis,
        scroll: i32,
        scrollbar: Option<ScrollbarState>,
    ) -> CanvasKey {
        CanvasKey {
            language: self.language,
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
            scrollbar,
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
