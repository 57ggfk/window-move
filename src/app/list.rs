use super::preview::pending_preview;
use super::view::truncate_title;
use super::{shortcuts, App, Message, ThumbnailMode};
use crate::layout::LayoutDirection;
use crate::model::{Screen, WindowInfo};
use crate::search::window_matches_query;
use iced::widget::{column, container, image, mouse_area, row, scrollable, text, Column};
use iced::{Alignment, Element, Length};

pub(super) const LIST_COLUMN_WIDTH: f32 = 370.0;
pub(super) const LIST_HEADER_HEIGHT: f32 = 30.0;
pub(super) const LIST_CARD_HEIGHT: f32 = 88.0;
pub(super) const LIST_EMPTY_HEIGHT: f32 = 60.0;
pub(super) const LIST_GROUP_GAP: f32 = 6.0;
pub(super) const LIST_SPACING: f32 = 4.0;

pub(super) fn list_group_height(wins: usize) -> f32 {
    LIST_HEADER_HEIGHT
        + wins as f32 * LIST_CARD_HEIGHT
        + if wins == 0 {
            LIST_EMPTY_HEIGHT
        } else {
            LIST_GROUP_GAP
        }
}

pub(super) fn list_group_heights(
    screens: &[Screen],
    groups: &[(usize, Vec<&WindowInfo>)],
) -> Vec<f32> {
    (0..screens.len())
        .map(|screen| {
            let wins = groups
                .iter()
                .find(|(index, _)| *index == screen)
                .map(|(_, wins)| wins.len())
                .unwrap_or(0);
            list_group_height(wins)
        })
        .collect()
}

pub(super) fn list_drop_screen(
    screens: &[Screen],
    groups: &[(usize, Vec<&WindowInfo>)],
    direction: LayoutDirection,
    x: f32,
    y: f32,
) -> Option<usize> {
    let heights = list_group_heights(screens, groups);
    match direction {
        LayoutDirection::Auto => {
            let column = (x / LIST_COLUMN_WIDTH) as usize;
            (column < heights.len()
                && x >= column as f32 * LIST_COLUMN_WIDTH
                && y >= 0.0
                && y < heights[column])
                .then_some(column)
        }
        LayoutDirection::Portrait => {
            let mut offset = 0.0;
            for (screen, &height) in heights.iter().enumerate() {
                if x >= 0.0 && x < LIST_COLUMN_WIDTH && y >= offset && y < offset + height {
                    return Some(screen);
                }
                offset += height + LIST_SPACING;
            }
            None
        }
    }
}

impl App {
    pub(super) fn list_view(&self) -> Element<'_, Message> {
        scrollable(self.grouped_list())
            .id(shortcuts::LIST)
            .on_scroll(|viewport| Message::ListScrolled(viewport.absolute_offset().y))
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    pub(super) fn window_groups(&self) -> Vec<(usize, Vec<&WindowInfo>)> {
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

    fn filtered(&self) -> Vec<&WindowInfo> {
        self.windows
            .iter()
            .filter(|w| window_matches_query(w, &self.query))
            .collect()
    }

    pub(super) fn grouped_list(&self) -> Column<'_, Message> {
        if self.drag.is_none() {
            return self.base_grouped_list();
        }
        let drag_hint = self.drag.as_ref().and_then(|drag| {
            let groups: Vec<_> = self
                .window_groups()
                .into_iter()
                .map(|(screen, wins)| {
                    (
                        screen,
                        wins.into_iter()
                            .filter(|win| win.hwnd != drag.hwnd)
                            .collect(),
                    )
                })
                .collect();
            list_drop_screen(
                &self.screens,
                &groups,
                self.direction,
                drag.cursor.0,
                drag.cursor.1,
            )
        });
        let mut col = column![].spacing(LIST_SPACING);
        let groups = self.window_groups();
        let columns = match self.direction {
            LayoutDirection::Portrait => 1,
            LayoutDirection::Auto => self.screens.len().max(1),
        };
        for column_index in 0..columns {
            let screen = column_index.min(self.screens.len().saturating_sub(1));
            let wins = groups
                .iter()
                .find(|(index, _)| *index == screen)
                .map(|(_, wins)| wins.as_slice())
                .unwrap_or(&[]);
            let mut group = column![text(self.screen_label(screen)).size(18)];
            for win in wins {
                let card = container(self.window_card(win)).id(shortcuts::row_id(win.hwnd));
                group = group.push(card);
            }
            let highlighted = drag_hint == Some(screen);
            if wins.is_empty() {
                group = group.push(self.empty_screen_card(screen, highlighted));
            } else if highlighted {
                group = group.push(container(text("松开以移动到此屏幕").size(12)));
            }
            let palette = self.palette();
            col = col.push(container(group.width(LIST_COLUMN_WIDTH)).padding(4).style(
                move |theme: &iced::Theme| {
                    let mut style = container::rounded_box(theme);
                    if highlighted {
                        style.background = Some(palette.selected_bg.into());
                        style.border = iced::Border {
                            color: palette.selected_border,
                            width: 2.0,
                            radius: 4.0.into(),
                        };
                    }
                    style
                },
            ));
        }
        col
    }

    fn base_grouped_list(&self) -> Column<'_, Message> {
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

    fn empty_screen_card(&self, screen: usize, hovered: bool) -> Element<'_, Message> {
        let palette = self.palette();
        let drop = container(text("拖放到此屏幕").size(14))
            .padding(12)
            .width(Length::Fill)
            .height(LIST_EMPTY_HEIGHT)
            .style(move |theme: &iced::Theme| {
                let mut style = container::rounded_box(theme);
                if hovered {
                    style.background = Some(palette.selected_bg.into());
                    style.border = iced::Border {
                        color: palette.selected_border,
                        width: 2.0,
                        radius: 4.0.into(),
                    };
                }
                style
            });
        mouse_area(drop)
            .on_release(Message::ListDropTarget(screen))
            .into()
    }

    fn window_card<'a>(&'a self, win: &'a WindowInfo) -> Element<'a, Message> {
        let hwnd = win.hwnd;
        let thumb_size = match self.thumb {
            ThumbnailMode::Large => (120, 68),
            ThumbnailMode::Small => (80, 46),
            ThumbnailMode::Compact => (48, 30),
        };
        let handle = self
            .previews
            .frames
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
        let selected =
            self.selected == Some(win.hwnd) || self.multi_select.selected.is_selected(win.hwnd);
        let palette = self.palette();
        let card =
            container(body)
                .padding(8)
                .width(Length::Fill)
                .style(move |_theme: &iced::Theme| {
                    let mut style = container::rounded_box(_theme);
                    if selected {
                        style.background = Some(palette.selected_bg.into());
                        style.border = iced::Border {
                            color: palette.selected_border,
                            width: 2.0,
                            radius: 4.0.into(),
                        };
                        style.shadow = iced::Shadow {
                            color: iced::Color::from_rgba(
                                palette.selected_border.r,
                                palette.selected_border.g,
                                palette.selected_border.b,
                                0.35,
                            ),
                            offset: iced::Vector::new(0.0, 1.0),
                            blur_radius: 4.0,
                        };
                    }
                    style
                });
        let area = mouse_area(card).on_press(Message::ListPress(hwnd));
        let drag = mouse_area(area).on_press(Message::ListDragStart(hwnd, 0.0, 0.0));
        self.menu.row(win.target(), drag.into())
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

    pub(super) fn screen_label(&self, screen: usize) -> String {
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
}
