use super::preview::pending_preview;
use super::view::truncate_title;
use super::{shortcuts, App, Message, ThumbnailMode};
use crate::model::WindowInfo;
use crate::search::window_matches_query;
use iced::widget::{column, container, image, row, scrollable, text, Column};
use iced::{Alignment, Element, Length};

impl App {
    fn filtered(&self) -> Vec<&WindowInfo> {
        self.windows
            .iter()
            .filter(|w| window_matches_query(w, &self.query))
            .collect()
    }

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

    fn grouped_list(&self) -> Column<'_, Message> {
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

    fn window_card<'a>(&'a self, win: &'a WindowInfo) -> Element<'a, Message> {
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
        let selected = self.selected == Some(win.hwnd);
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
        let area = iced::widget::mouse_area(card).on_press(Message::Select(win.hwnd));
        self.menu.row(win.target(), area.into())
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
