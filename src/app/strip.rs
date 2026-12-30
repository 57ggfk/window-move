use super::{App, Message};
use crate::layout::layout_dim_alpha;
use crate::layout::strip::{Strip, HEIGHT, LABEL, SLOT};
use crate::model::{ScreenTarget, WindowInfo, WindowState, WindowTarget};
use crate::win32;
use iced::widget::{container, image, pin, svg, text, tooltip, Row, Space};
use iced::{Alignment, Border, Element, Length, Point, Task};

impl App {
    pub(super) fn drop_minimized(&mut self, target: WindowTarget, point: Point) -> Task<Message> {
        if !iced::Rectangle::with_size(self.layout_viewport).contains(point)
            || self.view.mode() != super::ViewMode::Layout
            || self.batch_preview().is_some()
            || self.blurred
        {
            return Task::none();
        }
        let Some(window) = self
            .selected_window()
            .filter(|win| win.target() == target && win.state == WindowState::Minimized)
        else {
            return Task::none();
        };
        let geo = self.layout_geo().0;
        let rows = geo.strips(&self.windows, &self.strip_offsets, true);
        let Some(drop) = geo.minimized_drop(&rows, window.screen, point.x, point.y) else {
            return Task::none();
        };
        let Ok(screens) = win32::enumerate_screens() else {
            self.status = self.tr("batch_screen_invalid").into();
            return Task::none();
        };
        if screens != self.screens {
            let task = self.update(Message::DesktopScreensChanged(screens));
            self.status = self.tr("batch_screen_invalid").into();
            return task;
        }
        let before = win32::capture_position(target, &screens).ok();
        let Some(before) = before.filter(|before| {
            let live = before.placement();
            live.state == WindowState::Minimized
                && live.rect == window.rect
                && live.screen_index(&screens) == window.screen
                && win32::is_managed(window, &self.ignore_rules)
        }) else {
            let task = self.update(Message::Refresh);
            self.status = self.tr("target_stale").into();
            return task;
        };
        let destination = screens[drop.screen].target();
        match win32::move_minimized(before, &screens, destination, drop.point) {
            Ok(after) => {
                self.sync_z_order();
                self.last_move = Some(super::UndoBatch::single(before));
                self.status = self
                    .tr("moved_to")
                    .replace("{x}", &after.rect.left.to_string())
                    .replace("{y}", &after.rect.top.to_string());
                self.sync_window(target.hwnd, Some(after))
            }
            Err(error) => {
                let task = self.update(Message::Refresh);
                self.status = self
                    .tr("move_failed")
                    .replace("{error}", &error.to_string());
                task
            }
        }
    }

    pub(super) fn layout_strips(&self) -> Vec<Strip> {
        let dragging = self
            .drag
            .as_ref()
            .is_some_and(|drag| drag.minimized && drag.moved);
        self.layout_geo()
            .0
            .strips(&self.windows, &self.strip_offsets, dragging)
    }

    pub(super) fn reveal_strip_items(&mut self) {
        if self.view.mode() != super::ViewMode::Layout || self.layout_viewport.width <= 0. {
            return;
        }
        let rows = self.layout_strips();
        self.strip_offsets.clear();
        for row in rows.into_iter().filter(|row| row.overflow > 0) {
            let matches = |index: usize| {
                crate::search::window_matches_query(&self.windows[index], &self.query)
            };
            let selected = row.items.iter().position(|&index| {
                self.selected == Some(self.windows[index].hwnd) && matches(index)
            });
            let mut first = row.first;
            if let Some(pos) = selected {
                let earliest = (pos + 1).saturating_sub(row.visible().len());
                first = first.clamp(earliest, pos);
            } else if !self.query.trim().is_empty() && !row.visible().iter().copied().any(matches) {
                if let Some(pos) = row.items.iter().copied().position(matches) {
                    first = pos.min(row.overflow);
                }
            }
            self.strip_offsets.insert(row.screen, first);
        }
    }

    pub(super) fn scroll_strip(&mut self, target: ScreenTarget, step: i32) {
        let Some(screen) = target.index_in(&self.screens) else {
            return;
        };
        let Some(row) = self
            .layout_strips()
            .into_iter()
            .find(|row| row.screen == screen)
        else {
            return;
        };
        let first = row
            .first
            .saturating_add_signed(step as isize)
            .min(row.overflow);
        if first != row.first {
            self.strip_offsets.insert(screen, first);
            self.menu.cancel();
            self.template_menu.cancel();
        }
    }

    pub(super) fn press_strip(&mut self, target: WindowTarget, point: Point) {
        if self.view.mode() != super::ViewMode::Layout
            || self.blurred
            || self.composing
            || self.drag.is_some()
        {
            return;
        }
        let current = self
            .layout_strips()
            .iter()
            .find_map(|row| row.hit(point.x.floor() as i32, point.y.floor() as i32))
            .map(|index| self.windows[index].target());
        if current == Some(target) && self.batch_preview().is_none() {
            self.menu.cancel();
            self.drag_start(target.hwnd, point.x, point.y, self.layout_viewport);
        }
    }

    pub(super) fn strip_view(&self, strip: &Strip) -> Element<'_, Message> {
        let palette = self.palette();
        let target = self.drag.as_ref().is_some_and(|drag| {
            drag.minimized
                && drag.moved
                && self
                    .selected_window()
                    .is_some_and(|win| win.screen != strip.screen)
        });
        let mut row = Row::new().align_y(Alignment::Center).height(HEIGHT as f32);
        if strip.items.is_empty() {
            row = row.push(
                text(self.tr("minimized_drop"))
                    .size(12)
                    .width(Length::Fill)
                    .center(),
            );
        } else {
            let label = format!("{}  {}", self.tr("minimized_strip"), strip.items.len());
            row = row.push(
                text(label)
                    .width(LABEL as f32)
                    .size(12)
                    .center()
                    .color(palette.screen_label),
            );
            for &index in strip.visible() {
                row = row.push(self.strip_icon(&self.windows[index]));
            }
            if strip.overflow > 0 {
                let more = format!("+{}", strip.overflow);
                row = row.push(Space::new().width(Length::Fill)).push(
                    container(text(more).size(12).color(palette.screen_label)).padding([0, 6]),
                );
            }
        }
        let content = container(row)
            .width(strip.bounds.width() as f32)
            .style(move |_| container::Style {
                background: Some(palette.screen_bg.into()),
                border: Border {
                    color: if target {
                        palette.drag_border
                    } else {
                        palette.screen_border
                    },
                    width: if target { 2. } else { 1. },
                    radius: 5.into(),
                },
                ..Default::default()
            });
        pin(content)
            .x(strip.bounds.left as f32)
            .y(strip.bounds.top as f32)
            .into()
    }

    fn strip_icon<'a>(&'a self, win: &'a WindowInfo) -> Element<'a, Message> {
        let alpha = layout_dim_alpha(win, &self.query) as f32 / 255.;
        let palette = self.palette();
        let selected =
            self.selected == Some(win.hwnd) || self.multi_select.selected.is_selected(win.hwnd);
        let icon: Element<'_, Message> =
            match super::preview::Source::Icon.icon(self.previews.frames.get(&win.hwnd)) {
                Some(handle) => image(handle).opacity(alpha).width(22).height(22).into(),
                None => svg(super::preview::fallback_icon().clone())
                    .opacity(alpha)
                    .width(22)
                    .height(22)
                    .into(),
            };
        let slot = container(icon)
            .center_x(SLOT as f32)
            .center_y(SLOT as f32)
            .style(move |_| {
                if selected {
                    container::Style {
                        background: Some(palette.selected_bg.into()),
                        border: Border {
                            color: palette.selected_border,
                            width: 1.5,
                            radius: 5.into(),
                        },
                        ..Default::default()
                    }
                } else {
                    container::Style::default()
                }
            });
        if self.menu.state.is_open() || self.drag.is_some() {
            return slot.into();
        }
        let title = text(format!("{}\n{}", win.title, win.program))
            .size(13)
            .wrapping(iced::widget::text::Wrapping::WordOrGlyph);
        tooltip(
            slot,
            container(title).max_width(400),
            tooltip::Position::Top,
        )
        .style(container::bordered_box)
        .gap(4)
        .into()
    }
}
