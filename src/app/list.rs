use super::preview::{fitted_size, pending_preview, private_preview, pushpin};
use super::view::truncate_title;
use super::{shortcuts, App, Message, ThumbnailMode};
use crate::layout::LayoutDirection;
use crate::model::WindowInfo;
use crate::search::window_matches_query;
use iced::widget::{column, container, image, mouse_area, row, scrollable, text, Column};
use iced::{Alignment, Element, Length};

impl App {
    pub(super) fn list_view(&self) -> Element<'_, Message> {
        let list = scrollable(
            self.base_grouped_list()
                .padding(iced::Padding::ZERO.right(14))
                .width(Length::Fill),
        )
        .id(shortcuts::LIST)
        .on_scroll(|viewport| Message::ListScrolled(viewport.absolute_offset().y))
        .width(Length::Fill)
        .height(Length::Fill);
        let stack = iced::widget::stack![list].clip(true);
        if self.screens.is_empty()
            || !self
                .drag
                .as_ref()
                .is_some_and(|drag| drag.list && drag.moved)
        {
            return stack.into();
        }
        // Keep the scrolled list mounted. Screen targets cover the viewport,
        // so empty monitors are reachable even after scrolling a long list.
        let targets = self.screens.iter().enumerate().map(|(index, screen)| {
            let label = crate::i18n::screen_name(self.language, index);
            let target = container(text(label).size(15)).center(Length::Fill).style(
                move |theme: &iced::Theme| {
                    let mut style = container::bordered_box(theme);
                    style.background = Some(theme.palette().background.scale_alpha(0.93).into());
                    style
                },
            );
            let highlight = container(iced::widget::Space::new())
                .width(Length::Fill)
                .height(Length::Fill)
                .style(|theme: &iced::Theme| container::Style {
                    background: Some(theme.palette().primary.scale_alpha(0.15).into()),
                    border: iced::Border {
                        width: 2.,
                        color: theme.palette().primary,
                        radius: 4.0.into(),
                    },
                    ..Default::default()
                });
            mouse_area(iced::widget::hover(target, highlight))
                .interaction(iced::mouse::Interaction::Grabbing)
                .on_release(Message::ListDropTarget(screen.target()))
                .into()
        });
        let zones: Element<'_, Message> = match self.direction {
            LayoutDirection::Auto => iced::widget::Row::with_children(targets)
                .spacing(4)
                .width(Length::Fill)
                .height(Length::Fill)
                .into(),
            LayoutDirection::Portrait => Column::with_children(targets)
                .spacing(4)
                .width(Length::Fill)
                .height(Length::Fill)
                .into(),
        };
        stack.push(zones).into()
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

    fn base_grouped_list(&self) -> Column<'_, Message> {
        let mut col = column![].spacing(4);
        let groups = self.window_groups();
        if groups.is_empty() {
            let key = if self.query.trim().is_empty() {
                "empty_windows"
            } else {
                "empty_results"
            };
            return col.push(
                container(text(self.tr(key)).size(14))
                    .padding(14)
                    .width(Length::Fill),
            );
        }
        for (screen, wins) in groups {
            let title = self.screen_label(screen);
            col = col.push(text(title).size(15).line_height(iced::Pixels(22.)));
            for w in wins {
                col = col.push(container(self.window_card(w)).id(shortcuts::row_id(w.hwnd)));
            }
        }
        col
    }

    fn window_card<'a>(&'a self, win: &'a WindowInfo) -> Element<'a, Message> {
        let hwnd = win.hwnd;
        let thumb_size = match self.thumb {
            ThumbnailMode::Large => (120, 68),
            ThumbnailMode::Small => (80, 46),
            ThumbnailMode::Compact => (48, 30),
        };
        let preview = if self.privacy_mode {
            private_preview()
        } else {
            self.previews
                .frames
                .get(&win.hwnd)
                .map(|preview| &preview.list)
                .unwrap_or_else(|| pending_preview())
        };
        let image = image(preview)
            .width(thumb_size.0)
            .height(thumb_size.1)
            .content_fit(iced::ContentFit::Contain);
        let mut thumbnail = iced::widget::stack![image];
        if win.topmost {
            let bounds = iced::Size::new(thumb_size.0 as f32, thumb_size.1 as f32);
            let fitted = fitted_size(preview, bounds);
            let edge = 18_f32
                .min(bounds.height * 0.5)
                .min(fitted.width)
                .min(fitted.height);
            let pin = iced::widget::svg(pushpin()).width(edge).height(edge);
            thumbnail = thumbnail.push(
                container(
                    container(pin)
                        .align_right(fitted.width)
                        .height(fitted.height),
                )
                .center(Length::Fill),
            );
        }
        // Wrap between fields so narrow rows keep a Chinese state together.
        let metadata = self.window_meta(win);
        let fields = metadata.split_inclusive(" · ").map(|field| {
            text(field.to_owned())
                .size(11)
                .line_height(iced::Pixels(14.))
                .into()
        });
        let info = column![
            container(
                text(truncate_title(&win.title, 60))
                    .size(15)
                    .line_height(iced::Pixels(20.))
                    .wrapping(text::Wrapping::WordOrGlyph)
                    .width(Length::Fill)
            )
            .max_height(40)
            .clip(true),
            container(
                text(truncate_title(&win.program, 60))
                    .size(12)
                    .line_height(iced::Pixels(16.))
                    .wrapping(text::Wrapping::None)
                    .width(Length::Fill)
            )
            .clip(true),
            iced::widget::Row::with_children(fields).wrap(),
        ]
        .width(Length::Fill)
        .spacing(2);
        let body = row![thumbnail, info].spacing(10).align_y(Alignment::Center);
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
                        // tiny-skia draws shadows outside the scroll viewport and damage mask.
                        // The selection border stays inside the row.
                    }
                    style
                });
        let area = mouse_area(card)
            .interaction(iced::mouse::Interaction::Pointer)
            .on_press(Message::ListPress(hwnd));
        self.menu.row(win.target(), area.into())
    }

    pub(super) fn window_meta(&self, win: &WindowInfo) -> String {
        let mut label = format!(
            "{} · {}x{} · {}",
            crate::i18n::screen_name(self.language, win.screen),
            win.rect.width(),
            win.rect.height(),
            crate::i18n::state_name(self.language, win.state),
        );
        if win.topmost {
            label.push_str(" · ");
            label.push_str(self.tr("pinned"));
        }
        label
    }

    pub(super) fn screen_label(&self, index: usize) -> String {
        self.screens.get(index).map_or_else(
            || crate::i18n::screen_name(self.language, index),
            |screen| crate::i18n::screen_label(self.language, index, screen),
        )
    }
}
