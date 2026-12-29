use super::Message;
use crate::i18n::{self, Language};
use crate::model::{Rect, Screen, ScreenTarget, WindowInfo};
use iced::widget::{column, container, mouse_area, row, text, Column};
use iced::{Alignment, Border, Element, Length, Padding, Point, Rectangle, Size};
use iced_cube::theme::{radius, space, Tokens};

const GAP: f32 = space::MD;
const MIN_CARD_WIDTH: f32 = 140.0;
const MAX_CARD_WIDTH: f32 = 300.0;
const CARD_PADDING: f32 = space::SM;
const NUMBER_SIZE: f32 = 32.0;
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

fn row_widths(indices: &[usize], available: f32) -> Vec<f32> {
    let count = indices.len();
    if count == 0 {
        return Vec::new();
    }
    let gaps = GAP * (count - 1) as f32;
    let ideal = ((available - gaps) / count as f32).clamp(MIN_CARD_WIDTH, MAX_CARD_WIDTH);
    let used = ideal * count as f32 + gaps;
    let mut widths = vec![ideal; count];
    let mut remaining = (available - used).max(0.0) / count as f32;
    for (position, index) in indices.iter().enumerate() {
        let extra = remaining.min(MAX_CARD_WIDTH - ideal);
        widths[position] += extra;
        remaining -= extra;
        let _ = index;
    }
    widths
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
    let mut rows = screen_rows(screens, area.width);
    let available_height = area.height - CARD_PADDING * 2.0;
    let effective_gap = if area.height < 180.0 { 6.0 } else { GAP };
    loop {
        let gap_total = effective_gap * (rows.len() - 1).max(0) as f32;
        let min_height = if area.height < 180.0 { 44.0 } else { 94.0 };
        if (available_height - gap_total) / rows.len().max(1) as f32 >= min_height
            || rows.len() >= screens.len()
        {
            break;
        }
        let before: std::collections::HashSet<usize> =
            rows.iter().flat_map(|row| row.iter()).copied().collect();
        if rows.iter().map(Vec::len).max().unwrap_or(1) <= 1 {
            break;
        }
        let mut split = Vec::new();
        for row in &rows {
            if row.len() > 1 {
                let mid = row.len().div_ceil(2);
                split.push(row[..mid].to_vec());
                split.push(row[mid..].to_vec());
            } else {
                split.push(row.to_vec());
            }
        }
        let after: std::collections::HashSet<usize> =
            split.iter().flat_map(|row| row.iter()).copied().collect();
        if after.len() != before.len() || after.len() != screens.len() {
            break;
        }
        rows = split;
    }
    let gap_total = effective_gap * (rows.len() - 1).max(0) as f32;
    let mut card_height = (available_height - gap_total) / rows.len().max(1) as f32;
    card_height = card_height.clamp(if area.height < 180.0 { 40.0 } else { 94.0 }, 240.0);
    card_height = card_height.min((available_height - gap_total) / rows.len().max(1) as f32);
    let display_height = (card_height - if area.height < 220.0 { 26.0 } else { 42.0 }).max(12.0);
    let compact = area.height < 220.0;
    let mut cards = Vec::new();
    let top = area.y + CARD_PADDING;
    for (row_index, indices) in rows.iter().enumerate() {
        let widths = row_widths(indices, area.width);
        let row_width: f32 = widths.iter().sum::<f32>() + GAP * (indices.len() - 1).max(0) as f32;
        let mut x = area.x + (area.width - row_width).max(0.0) * 0.5;
        let y = top + row_index as f32 * (card_height + effective_gap);
        for (column_index, &index) in indices.iter().enumerate() {
            let width = widths[column_index];
            let rect = Rectangle::new(Point::new(x, y), Size::new(width, card_height));
            let display = display_rect(&rect, &screens[index], display_height, compact);
            cards.push(Card {
                screen: index,
                rect,
                display,
            });
            x += width + GAP;
        }
    }
    Panel { area, cards }
}

fn display_rect(
    card: &Rectangle,
    screen: &Screen,
    display_height: f32,
    compact: bool,
) -> Rectangle {
    let work = screen.work_rect.unwrap_or(screen.rect);
    let ratio = (work.width().max(1) as f32 / work.height().max(1) as f32).clamp(0.35, 3.2);
    let available = Size::new(card.width - CARD_PADDING * 2.0, display_height);
    let mut size = Size::new(
        available.width.min(available.height * ratio),
        available.height,
    );
    if size.width > available.width {
        size = Size::new(available.width, available.width / ratio);
    }
    Rectangle::new(
        Point::new(
            card.x + (card.width - size.width) * 0.5,
            card.y + if compact { 16.0 } else { 30.0 } + (available.height - size.height) * 0.5,
        ),
        size,
    )
}

pub(super) fn target_from_screen(screen: &Screen) -> ScreenTarget {
    screen.target()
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
    let width = window_rect.width().max(1);
    let height = window_rect.height().max(1);
    let left = screen.rect.left + (screen.rect.width() - width) / 2;
    let top = screen.rect.top + (screen.rect.height() - height) / 2;
    let scale_x = display.width / work.width().max(1) as f32;
    let scale_y = display.height / work.height().max(1) as f32;
    let x = display.x + (left - work.left) as f32 * scale_x;
    let y = display.y + (top - work.top) as f32 * scale_y;
    let size = Size::new(width as f32 * scale_x, height as f32 * scale_y);
    Rectangle::new(
        Point::new(x.max(display.x), y.max(display.y)),
        Size::new(
            size.width.min(display.x + display.width - x.max(display.x)),
            size.height
                .min(display.y + display.height - y.max(display.y)),
        ),
    )
}

pub(super) fn view<'a>(
    panel: &'a Panel,
    screens: &'a [Screen],
    sources: &[&'a WindowInfo],
    hover: Option<usize>,
    selected_count: usize,
    language: Language,
    window_rects: &[Rect],
) -> Element<'a, Message> {
    let scrim: Element<'a, Message> = container(iced::widget::Space::new())
        .width(Length::Fill)
        .height(Length::Fill)
        .style(|theme: &iced::Theme| {
            let palette = theme.palette();
            container::Style {
                background: Some(palette.background.scale_alpha(0.90).into()),
                ..Default::default()
            }
        })
        .into();
    let header = if selected_count > 1 {
        i18n::tr(language, "drag_selected_count").replace("{count}", &selected_count.to_string())
    } else {
        i18n::tr(language, "drag_drop_hint").to_string()
    };
    let mut row_children: Vec<Element<'a, Message>> = Vec::new();
    let mut row_chunks = Vec::new();
    let mut start = 0;
    while start < panel.cards.len() {
        let row_y = panel.cards[start].rect.y;
        let end = panel.cards[start..]
            .iter()
            .take_while(|card| (card.rect.y - row_y).abs() < 0.5)
            .count();
        row_chunks.push((start..start + end).collect::<Vec<_>>());
        start += end;
    }
    for row_indices in row_chunks {
        let cards = panel
            .cards
            .iter()
            .enumerate()
            .filter(|(index, _)| row_indices.contains(index))
            .map(|(_, card)| card)
            .map(|card| {
                card_view(
                    card,
                    screens,
                    sources,
                    hover == Some(card.screen),
                    language,
                    window_rects,
                )
            });
        let widths = row_indices
            .iter()
            .map(|index| panel.cards[*index].rect.width)
            .collect::<Vec<_>>();
        let mut row = iced::widget::Row::new().spacing(GAP);
        for (card, width) in cards.zip(widths) {
            row = row.push(container(card).width(width));
        }
        row_children.push(
            container(row)
                .width(Length::Shrink)
                .align_x(Alignment::Center)
                .height(Length::Shrink)
                .into(),
        );
    }
    let mut body = Column::new().spacing(4).width(Length::Fill);
    body = body.push(text(header).size(12));
    for row in row_children {
        body = body.push(row);
    }
    let surface = container(body)
        .padding(CARD_PADDING)
        .width(panel.area.width)
        .height(Length::Shrink)
        .style(|theme: &iced::Theme| {
            let tokens = Tokens::of(theme);
            container::Style {
                background: Some(tokens.popover.into()),
                border: Border {
                    color: tokens.border,
                    width: 1.0,
                    radius: radius::LG.into(),
                },
                ..Default::default()
            }
        });
    let centered = container(surface)
        .width(panel.area.width)
        .height(Length::Fill)
        .align_y(Alignment::Start)
        .padding(Padding {
            top: 8.0,
            right: 8.0,
            bottom: 8.0,
            left: 8.0,
        });
    let surface: Element<'a, Message> =
        mouse_area(centered).on_release(Message::ListDragEnd).into();
    iced::widget::stack![scrim, surface].into()
}

fn panel_footer<'a>(hovered: bool, language: Language) -> Element<'a, Message> {
    if hovered {
        text(i18n::tr(language, "drag_drop_hint")).size(10).into()
    } else {
        iced::widget::Space::new().height(10.0).into()
    }
}

fn card_view<'a>(
    card: &'a Card,
    screens: &'a [Screen],
    sources: &[&'a WindowInfo],
    hovered: bool,
    language: Language,
    window_rects: &[Rect],
) -> Element<'a, Message> {
    let screen = &screens[card.screen];
    let sources_here: Vec<&WindowInfo> = sources
        .iter()
        .copied()
        .filter(|win| win.screen == card.screen)
        .collect();
    let source = sources_here.first().copied();
    let work = screen.work_rect.unwrap_or(screen.rect);
    let (width, height) = screen.resolution();
    let mut title = format!(
        "{} · {}×{}",
        i18n::screen_name(language, card.screen),
        width,
        height
    );
    if screen.primary {
        title.push_str(" · ");
        title.push_str(i18n::tr(language, "primary"));
    }
    let label = text(title).size(11);
    let number = text(format!("{}", card.screen + 1))
        .size(NUMBER_SIZE)
        .width(Length::Fixed(36.0))
        .align_x(Alignment::Center);
    let head = if source.is_some() {
        row![
            number,
            column![
                label,
                text(i18n::tr(language, "drag_current_screen")).size(10)
            ]
            .spacing(1)
        ]
        .spacing(4)
        .align_y(Alignment::Center)
    } else {
        row![number, label].spacing(4).align_y(Alignment::Center)
    };
    let mut diagram = iced::widget::canvas::Canvas::new(ScreenDiagram {
        display: card.display,
        work,
        screen: screen.clone(),
        source_rects: sources_here.iter().map(|win| win.rect).collect(),
        window_rects: if hovered {
            window_rects.to_vec()
        } else {
            Vec::new()
        },
        hovered,
    });
    diagram = diagram
        .width(card.display.width)
        .height(card.display.height);
    let mut content = column![head, diagram]
        .spacing(2)
        .width(Length::Fill)
        .height(Length::Fill);
    if card.rect.height >= 94.0 {
        content = content.push(panel_footer(hovered, language));
    }
    let body = container(content)
        .width(card.rect.width)
        .height(card.rect.height)
        .padding(CARD_PADDING)
        .style(move |theme: &iced::Theme| {
            let tokens = Tokens::of(theme);
            let color = if hovered {
                TARGET_BLUE
            } else if source.is_some() {
                SOURCE_GREEN
            } else {
                tokens.border
            };
            container::Style {
                background: Some(tokens.popover.into()),
                border: Border {
                    color,
                    width: if hovered {
                        3.0
                    } else if source.is_some() {
                        1.5
                    } else {
                        1.0
                    },
                    radius: radius::LG.into(),
                },
                ..Default::default()
            }
        });
    mouse_area(body)
        .interaction(iced::mouse::Interaction::Grabbing)
        .on_release(Message::ListDropTarget(target_from_screen(screen)))
        .into()
}

struct ScreenDiagram {
    display: Rectangle,
    work: Rect,
    screen: Screen,
    source_rects: Vec<Rect>,
    window_rects: Vec<Rect>,
    hovered: bool,
}

impl iced::widget::canvas::Program<Message> for ScreenDiagram {
    type State = ();

    fn draw(
        &self,
        _state: &(),
        renderer: &iced::Renderer,
        _theme: &iced::Theme,
        bounds: Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<iced::widget::canvas::Geometry> {
        let mut frame = iced::widget::canvas::Frame::new(renderer, bounds.size());
        let tokens = Tokens::of(_theme);
        let local = Rectangle::new(
            Point::new(self.display.x - bounds.x, self.display.y - bounds.y),
            self.display.size(),
        );
        frame.fill_rectangle(
            local.position(),
            local.size(),
            tokens.muted.scale_alpha(0.40),
        );
        let work = Rectangle::new(
            Point::new(
                local.x
                    + (self.work.left - self.screen.rect.left) as f32
                        / self.screen.rect.width().max(1) as f32
                        * local.width,
                local.y
                    + (self.work.top - self.screen.rect.top) as f32
                        / self.screen.rect.height().max(1) as f32
                        * local.height,
            ),
            Size::new(
                self.work.width().max(1) as f32 / self.screen.rect.width().max(1) as f32
                    * local.width,
                self.work.height().max(1) as f32 / self.screen.rect.height().max(1) as f32
                    * local.height,
            ),
        );
        frame.stroke(
            &iced::widget::canvas::Path::rectangle(work.position(), work.size()),
            iced::widget::canvas::Stroke::default()
                .with_color(tokens.muted_foreground.scale_alpha(0.60))
                .with_width(1.0),
        );
        frame.stroke(
            &iced::widget::canvas::Path::rectangle(local.position(), local.size()),
            iced::widget::canvas::Stroke::default()
                .with_color(tokens.border)
                .with_width(1.0),
        );
        for source_rect in &self.source_rects {
            if let Some(footprint) = source_footprint(self.display, self.work, *source_rect) {
                let rect = Rectangle::new(
                    Point::new(footprint.x - bounds.x, footprint.y - bounds.y),
                    footprint.size(),
                );
                frame.fill_rectangle(rect.position(), rect.size(), SOURCE_GREEN.scale_alpha(0.28));
                frame.stroke(
                    &iced::widget::canvas::Path::rectangle(rect.position(), rect.size()),
                    iced::widget::canvas::Stroke::default()
                        .with_color(SOURCE_GREEN)
                        .with_width(1.5),
                );
            }
        }
        if self.hovered {
            for window_rect in &self.window_rects {
                let rect = drop_footprint(self.display, self.work, &self.screen, *window_rect);
                let rect = Rectangle::new(
                    Point::new(rect.x - bounds.x, rect.y - bounds.y),
                    rect.size(),
                );
                frame.fill_rectangle(rect.position(), rect.size(), TARGET_BLUE.scale_alpha(0.18));
                let mut stroke = iced::widget::canvas::Stroke::default()
                    .with_color(TARGET_BLUE)
                    .with_width(3.0);
                stroke.line_dash = iced::widget::canvas::LineDash {
                    segments: &[6.0, 4.0],
                    offset: 0,
                };
                frame.stroke(
                    &iced::widget::canvas::Path::rectangle(rect.position(), rect.size()),
                    stroke,
                );
            }
        }
        vec![frame.into_geometry()]
    }
}
