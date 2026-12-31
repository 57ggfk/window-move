use super::preview::{
    fitted_size, hidden_preview_title, list_icon_placement, list_pin_edge, pushpin, IconCanvas,
    Picture, PlaceholderCanvas,
};
use super::view::truncate_title;
use super::{shortcuts, App, Message, ThumbnailMode};
use crate::model::WindowInfo;
use crate::search::window_matches_query;
use iced::widget::{
    canvas, column, container, image, mouse_area, row, scrollable, svg, text, Column,
};
use iced::{Alignment, Element, Length, Padding, Size};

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
        let Some(panel) = self.list_drag_panel.as_ref().filter(|panel| {
            !panel.cards.is_empty()
                && self.screens.len() > 1
                && self
                    .drag
                    .as_ref()
                    .is_some_and(|drag| drag.list && drag.moved)
        }) else {
            return stack.into();
        };
        let hover = self.drag.as_ref().and_then(|drag| drag.list_hover);
        let sources: Vec<&WindowInfo> = self
            .windows
            .iter()
            .filter(|win| {
                self.selected == Some(win.hwnd) || self.multi_select().is_selected(win.hwnd)
            })
            .collect();
        stack
            .push(super::list_drag::view(
                panel,
                &self.screens,
                sources,
                hover,
                self.language,
            ))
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
            ThumbnailMode::Compact => (32, 32),
        };
        let bounds = Size::new(thumb_size.0 as f32, thumb_size.1 as f32);
        let source = self.preview_source().for_window(win);
        let frame = self.previews.frames.get(&hwnd);
        let (content, fitted): (Element<'a, Message>, Size) =
            if self.thumb == ThumbnailMode::Compact {
                (
                    canvas(IconCanvas {
                        icon: source.icon(frame).cloned(),
                        placement: list_icon_placement(self.thumb),
                        display_scale: self.display_scale,
                    })
                    .width(bounds.width)
                    .height(bounds.height)
                    .into(),
                    bounds,
                )
            } else {
                match source.picture(frame, super::ViewMode::List) {
                    Picture::Image(handle) => {
                        let fitted = fitted_size(handle, bounds);
                        let tint = self.palette().screen_bg;
                        let image = image(handle)
                            .width(fitted.width)
                            .height(fitted.height)
                            .content_fit(iced::ContentFit::Contain);
                        (
                            container(image)
                                .style(move |_| container::Style {
                                    background: (source == super::preview::Source::Glass)
                                        .then_some(tint.into()),
                                    ..Default::default()
                                })
                                .center_x(bounds.width)
                                .center_y(bounds.height)
                                .into(),
                            fitted,
                        )
                    }
                    Picture::Placeholder { icon } => (
                        canvas(PlaceholderCanvas {
                            palette: self.palette(),
                            icon: icon.cloned(),
                            placement: list_icon_placement(self.thumb),
                            display_scale: self.display_scale,
                            title: (source == super::preview::Source::Hidden)
                                .then(|| hidden_preview_title(win, self.language)),
                        })
                        .width(bounds.width)
                        .height(bounds.height)
                        .into(),
                        bounds,
                    ),
                }
            };
        let mut thumbnail = iced::widget::stack![content]
            .width(bounds.width)
            .height(bounds.height);
        if win.topmost {
            let edge = list_pin_edge(self.thumb)
                .min(fitted.width * 0.5)
                .min(fitted.height * 0.5)
                .max(1.0);
            let left = ((bounds.width - fitted.width) / 2.0 + fitted.width - edge - 1.0).max(0.0);
            let top = ((bounds.height - fitted.height) / 2.0 + 1.0).max(0.0);
            let pin = svg(pushpin()).width(edge).height(edge);
            thumbnail = thumbnail.push(
                container(pin)
                    .padding(Padding {
                        top,
                        left,
                        right: 0.0,
                        bottom: 0.0,
                    })
                    .width(bounds.width)
                    .height(bounds.height),
            );
        }
        // Wrap between fields so narrow rows keep a Chinese state together.
        let mut metadata = self.window_meta(win);
        if let Some(key) = source.status(frame) {
            metadata.push_str(" · ");
            metadata.push_str(self.tr(key));
        }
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
                    // A stable surface under translucent previews also invalidates
                    // the whole rounded row when privacy changes the thumbnail layer.
                    let private = matches!(
                        source,
                        super::preview::Source::Glass | super::preview::Source::Hidden
                    );
                    if private {
                        style.background = Some(palette.screen_bg.into());
                    }
                    if selected {
                        let background = if private {
                            super::preview::over(palette.screen_bg, palette.selected_bg)
                        } else {
                            palette.selected_bg
                        };
                        style.background = Some(background.into());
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
