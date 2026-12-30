use super::Message;
use crate::i18n::{self, Language};
use crate::model::{Rect, Screen, WindowInfo};
use iced::widget::canvas::{self, Canvas, Frame, Path, Stroke, Text};
use iced::{mouse, Element, Length, Point, Rectangle, Size};
use iced_cube::theme::{radius, space, Tokens};

const GAP: f32 = space::MD;
const MIN_CARD_WIDTH: f32 = 140.0;
const MAX_CARD_WIDTH: f32 = 300.0;
const CARD_PADDING: f32 = space::SM;
const HEADER_HEIGHT: f32 = 32.;
const SOURCE_GREEN: iced::Color = iced::Color {
    r: 0.09,
    g: 0.60,
    b: 0.32,
    a: 1.0,
};
const TARGET_BLUE: iced::Color = iced::Color {
    r: 0.10,
    g: 0.38,
    b: 0.90,
    a: 1.0,
};

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Card {
    pub(super) screen: usize,
    pub(super) rect: Rectangle,
    pub(super) display: Rectangle,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Panel {
    pub(super) area: Rectangle,
    pub(super) cards: Vec<Card>,
}

fn center(screen: &Screen) -> (f64, f64) {
    let rect = screen.rect;
    (
        (rect.left as f64 + rect.right as f64) * 0.5,
        (rect.top as f64 + rect.bottom as f64) * 0.5,
    )
}

fn is_landscape(screen: &Screen) -> bool {
    screen.rect.width() > screen.rect.height()
}

/// Group screen indices into physical rows, preserving left/right and top/bottom order.
/// Compact horizontal groups for 2-6 screens, with wrapping for narrow or larger sets.
pub(super) fn screen_rows(screens: &[Screen], available_width: f32) -> Vec<Vec<usize>> {
    if screens.is_empty() {
        return Vec::new();
    }
    let mut indices: Vec<usize> = (0..screens.len()).collect();
    let mostly_landscape = screens.iter().all(is_landscape);
    let vertical_pair = screens.len() == 2
        && (center(&screens[0]).1 - center(&screens[1]).1).abs()
            > (center(&screens[0]).0 - center(&screens[1]).0).abs();
    let max_per_row = (((available_width + GAP) / (MIN_CARD_WIDTH + GAP)).floor() as usize)
        .clamp(1, screens.len());

    if screens.len() == 2 && !vertical_pair {
        indices.sort_by(|left, right| {
            center(&screens[*left])
                .0
                .total_cmp(&center(&screens[*right]).0)
        });
        let narrow = available_width < MIN_CARD_WIDTH * 2.0 + GAP || !mostly_landscape;
        return if narrow {
            indices.sort_by(|left, right| {
                center(&screens[*left])
                    .1
                    .total_cmp(&center(&screens[*right]).1)
            });
            vec![vec![indices[0]], vec![indices[1]]]
        } else {
            vec![indices]
        };
    }

    let band_tolerance = (available_width * 0.25).max(120.0) as f64;
    let mut bands: Vec<Vec<usize>> = Vec::new();
    for index in indices {
        let cy = center(&screens[index]).1;
        if let Some(band) = bands.iter_mut().find(|band| {
            band.iter()
                .any(|other| (center(&screens[*other]).1 - cy).abs() <= band_tolerance)
        }) {
            band.push(index);
        } else {
            bands.push(vec![index]);
        }
    }
    bands.sort_by(|left, right| {
        let left_y = left
            .iter()
            .map(|index| center(&screens[*index]).1)
            .sum::<f64>()
            / left.len() as f64;
        let right_y = right
            .iter()
            .map(|index| center(&screens[*index]).1)
            .sum::<f64>()
            / right.len() as f64;
        left_y.total_cmp(&right_y)
    });
    for band in &mut bands {
        band.sort_by(|left, right| {
            center(&screens[*left])
                .0
                .total_cmp(&center(&screens[*right]).0)
        });
    }

    let target = match screens.len() {
        3 if mostly_landscape && max_per_row >= 3 => 3,
        4 if max_per_row >= 2 => 2,
        5 if max_per_row >= 3 => 3,
        6 if max_per_row >= 3 => 3,
        _ => max_per_row,
    };
    let mut rows: Vec<Vec<usize>> = Vec::new();
    for band in bands {
        let chunks = band.len().div_ceil(target.max(1));
        let chunk_size = band.len().div_ceil(chunks.max(1));
        for chunk in band.chunks(chunk_size.max(1)) {
            rows.push(chunk.to_vec());
        }
    }
    rows
}

/// Compute a stable card layout inside the list's available area.
pub(super) fn layout(area: Rectangle, screens: &[Screen]) -> Panel {
    if screens.len() <= 1 || area.width < 1.0 || area.height < 1.0 {
        return Panel {
            area,
            cards: Vec::new(),
        };
    }
    let width = (area.width - 2. * CARD_PADDING).max(1.);
    let height = (area.height - HEADER_HEIGHT - CARD_PADDING).max(1.);
    let mut rows = screen_rows(screens, width);
    // A short viewport needs more columns, never more rows. Keep the physical
    // reading order when the full-size cards no longer fit vertically.
    if height / (rows.len() as f32) < 42. {
        let columns = (width / 102.).floor().max(1.) as usize;
        let order: Vec<_> = rows.into_iter().flatten().collect();
        rows = order.chunks(columns).map(<[_]>::to_vec).collect();
    }
    let pitch = height / rows.len() as f32;
    let gap = GAP.min(pitch * 0.12);
    let card_height = ((height + gap) / rows.len() as f32 - gap).min(240.);
    let mut cards = Vec::with_capacity(screens.len());
    let mut y = area.y + HEADER_HEIGHT;
    for row in rows {
        let count = row.len() as f32;
        let card_width = ((width + gap) / count - gap).min(MAX_CARD_WIDTH);
        let row_width = (card_width + gap) * count - gap;
        let mut x = area.center_x() - row_width * 0.5;
        for index in row {
            let rect = Rectangle::new(Point::new(x, y), Size::new(card_width, card_height));
            let display = display_rect(rect, &screens[index]);
            cards.push(Card {
                screen: index,
                rect,
                display,
            });
            x += card_width + gap;
        }
        y += card_height + gap;
    }
    Panel { area, cards }
}

fn display_rect(card: Rectangle, screen: &Screen) -> Rectangle {
    let slot = if card.height < 90. {
        // Compact cards put the diagram next to the label.
        Rectangle {
            x: card.x + card.width * 0.70,
            y: card.y + 3.,
            width: card.width * 0.30 - 5.,
            height: card.height - 6.,
        }
    } else {
        Rectangle {
            x: card.x + CARD_PADDING,
            y: card.y + 42.,
            width: card.width - 2. * CARD_PADDING,
            height: card.height - 42. - CARD_PADDING,
        }
    };
    let work = screen.work_rect.unwrap_or(screen.rect);
    let ratio = work.width().max(1) as f32 / work.height().max(1) as f32;
    let width = slot.width.min(slot.height * ratio).max(1.);
    let height = width / ratio;
    Rectangle::new(
        Point::new(slot.center_x() - width / 2., slot.center_y() - height / 2.),
        Size::new(width, height),
    )
}

pub(super) fn hit_screen(panel: &Panel, point: Point) -> Option<usize> {
    panel
        .cards
        .iter()
        .find(|card| card.rect.contains(point))
        .map(|card| card.screen)
}

/// Real window position relative to the source screen's work area, mapped into the card.
pub(super) fn source_footprint(
    display: Rectangle,
    work: Rect,
    window_rect: Rect,
) -> Option<Rectangle> {
    let width = work.width().max(1) as f32;
    let height = work.height().max(1) as f32;
    let left = display.x + (window_rect.left - work.left) as f32 / width * display.width;
    let top = display.y + (window_rect.top - work.top) as f32 / height * display.height;
    let right = display.x + (window_rect.right - work.left) as f32 / width * display.width;
    let bottom = display.y + (window_rect.bottom - work.top) as f32 / height * display.height;
    let origin_x = left.max(display.x);
    let origin_y = top.max(display.y);
    let far_x = right.min(display.x + display.width);
    let far_y = bottom.min(display.y + display.height);
    (far_x > origin_x && far_y > origin_y).then(|| {
        Rectangle::new(
            Point::new(origin_x, origin_y),
            Size::new(far_x - origin_x, far_y - origin_y),
        )
    })
}

/// Predicted landing rectangle using the same centered formula as `move_window_to_screen`.
pub(super) fn drop_footprint(
    display: Rectangle,
    work: Rect,
    screen: &Screen,
    window_rect: Rect,
) -> Rectangle {
    let centered = crate::batch::centered(window_rect, &screen.rect);
    source_footprint(display, work, centered).unwrap_or_default()
}

pub(super) fn view<'a>(
    panel: &'a Panel,
    screens: &'a [Screen],
    sources: Vec<&'a WindowInfo>,
    hover: Option<usize>,
    language: Language,
) -> Element<'a, Message> {
    Canvas::new(Picker {
        panel,
        screens,
        sources,
        hover,
        language,
    })
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

struct Picker<'a> {
    panel: &'a Panel,
    screens: &'a [Screen],
    sources: Vec<&'a WindowInfo>,
    hover: Option<usize>,
    language: Language,
}

impl canvas::Program<Message> for Picker<'_> {
    type State = ();

    fn update(
        &self,
        _: &mut (),
        event: &iced::Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<canvas::Action<Message>> {
        if self.panel.area != bounds {
            return Some(canvas::Action::publish(Message::ListDragEnd).and_capture());
        }
        match event {
            iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                let message = cursor
                    .position_over(bounds)
                    .and_then(|point| hit_screen(self.panel, point))
                    .map(|index| Message::ListDropTarget(self.screens[index].target()))
                    .unwrap_or(Message::ListDragEnd);
                Some(canvas::Action::publish(message).and_capture())
            }
            iced::Event::Mouse(mouse::Event::WheelScrolled { .. }) => {
                Some(canvas::Action::capture())
            }
            _ => None,
        }
    }

    fn draw(
        &self,
        _: &(),
        renderer: &iced::Renderer,
        theme: &iced::Theme,
        bounds: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let tokens = Tokens::of(theme);
        frame.fill_rectangle(Point::ORIGIN, bounds.size(), theme.palette().background);
        let heading = match (self.sources.len(), self.hover) {
            (1, Some(index)) => format!(
                "{} {}",
                i18n::tr(self.language, "move_to_screen"),
                index + 1
            ),
            (1, None) => i18n::tr(self.language, "drag_drop_hint").to_owned(),
            (count, hover) => {
                let mut label = i18n::tr(self.language, "drag_selected_count")
                    .replace("{count}", &count.to_string());
                if let Some(index) = hover {
                    label.push_str(&format!(" → {}", i18n::screen_name(self.language, index)));
                }
                label
            }
        };
        frame.fill_text(Text {
            content: heading,
            position: Point::new(CARD_PADDING, 5.),
            color: tokens.foreground,
            size: iced::Pixels(if bounds.width < 280. { 10. } else { 13. }),
            ..Default::default()
        });
        // Pointer events and panel geometry are in window coordinates. Only
        // the canvas drawing needs translation to the list's local origin.
        let offset = bounds.position() - Point::ORIGIN;
        for card in &self.panel.cards {
            let rect = card.rect - offset;
            let display = card.display - offset;
            let screen = &self.screens[card.screen];
            let work = screen.work_rect.unwrap_or(screen.rect);
            let source = self.sources.iter().any(|win| win.screen == card.screen);
            let hovered = self.hover == Some(card.screen);
            let outline = Path::rounded_rectangle(rect.position(), rect.size(), radius::LG.into());
            frame.fill(&outline, tokens.popover);
            let (color, thickness) = if hovered {
                (TARGET_BLUE, 3.)
            } else if source {
                (SOURCE_GREEN, 2.)
            } else {
                (tokens.border, 1.)
            };
            frame.stroke(
                &outline,
                Stroke::default().with_width(thickness).with_color(color),
            );
            let (w, h) = screen.resolution();
            let compact = rect.height < 90.;
            let narrow = rect.width < if compact { 240. } else { 185. };
            let mut label = i18n::screen_name(self.language, card.screen);
            if screen.primary {
                if narrow {
                    label.push_str(" ★");
                } else {
                    label.push_str(" · ");
                    label.push_str(i18n::tr(self.language, "primary"));
                }
            }
            let mut lines = 1;
            if narrow {
                label.push('\n');
                lines += 1;
            } else {
                label.push_str(" · ");
            }
            label.push_str(&format!("{w}×{h}"));
            if source {
                label.push('\n');
                label.push_str(i18n::tr(self.language, "drag_current_screen"));
                lines += 1;
            }
            let text_width = if compact {
                display.x - rect.x - CARD_PADDING - 3.
            } else {
                rect.width - 2. * CARD_PADDING
            };
            let text_height = if compact { rect.height - 5. } else { 38. };
            let font_size = (text_height / (lines as f32 * 1.3))
                .min(text_width / if narrow { 7.6 } else { 15.5 })
                .clamp(7., 12.);
            frame.fill_text(Text {
                content: label,
                position: Point::new(
                    rect.x + CARD_PADDING,
                    if compact {
                        rect.center_y()
                    } else {
                        rect.y + 21.
                    },
                ),
                align_y: iced::alignment::Vertical::Center,
                color: tokens.foreground,
                size: iced::Pixels(font_size),
                ..Default::default()
            });
            frame.fill_rectangle(display.position(), display.size(), tokens.muted);
            frame.stroke_rectangle(
                display.position(),
                display.size(),
                Stroke::default().with_color(tokens.muted_foreground),
            );
            for win in &self.sources {
                if win.screen == card.screen {
                    if let Some(footprint) = source_footprint(display, work, win.rect) {
                        frame.fill_rectangle(
                            footprint.position(),
                            footprint.size(),
                            SOURCE_GREEN.scale_alpha(0.28),
                        );
                        frame.stroke_rectangle(
                            footprint.position(),
                            footprint.size(),
                            Stroke::default().with_color(SOURCE_GREEN).with_width(1.5),
                        );
                    }
                }
                if hovered {
                    let landing = drop_footprint(display, work, screen, win.rect);
                    frame.fill_rectangle(
                        landing.position(),
                        landing.size(),
                        TARGET_BLUE.scale_alpha(0.18),
                    );
                    let mut stroke = Stroke::default()
                        .with_color(TARGET_BLUE)
                        .with_width(if compact { 1.5 } else { 2.5 });
                    stroke.line_dash = canvas::LineDash {
                        segments: &[5., 3.],
                        offset: 0,
                    };
                    frame.stroke_rectangle(landing.position(), landing.size(), stroke);
                }
            }
        }
        vec![frame.into_geometry()]
    }
}
