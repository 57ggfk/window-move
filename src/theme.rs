use crate::settings::ThemeMode;
use iced::widget::scrollable;
use iced::Color;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResolvedTheme {
    Light,
    Dark,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScrollbarState {
    Active,
    Hovered,
    Dragged,
}

impl ScrollbarState {
    fn status(self) -> scrollable::Status {
        match self {
            Self::Active => scrollable::Status::Active {
                is_horizontal_scrollbar_disabled: true,
                is_vertical_scrollbar_disabled: false,
            },
            Self::Hovered => scrollable::Status::Hovered {
                is_horizontal_scrollbar_hovered: false,
                is_vertical_scrollbar_hovered: true,
                is_horizontal_scrollbar_disabled: true,
                is_vertical_scrollbar_disabled: false,
            },
            Self::Dragged => scrollable::Status::Dragged {
                is_horizontal_scrollbar_dragged: false,
                is_vertical_scrollbar_dragged: true,
                is_horizontal_scrollbar_disabled: true,
                is_vertical_scrollbar_disabled: false,
            },
        }
    }
}

/// Track and thumb colors from the same iced scrollable style the sidebar uses.
pub fn scrollbar_colors(theme: &iced::Theme, state: ScrollbarState) -> (Color, Color) {
    let style = scrollable::default(theme, state.status());
    let rail = style.vertical_rail;
    let track = rail
        .background
        .as_ref()
        .map(solid_color)
        .unwrap_or(Color::TRANSPARENT);
    let thumb = solid_color(&rail.scroller.background);
    (track, thumb)
}

fn solid_color(background: &iced::Background) -> Color {
    match background {
        iced::Background::Color(color) => *color,
        iced::Background::Gradient(_) => Color::TRANSPARENT,
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ThemePalette {
    pub screen_bg: Color,
    pub screen_border: Color,
    pub screen_label: Color,
    pub card_bg: Color,
    pub card_border: Color,
    pub selected_bg: Color,
    pub selected_border: Color,
    pub drag_border: Color,
    pub dimmed_text: Color,
}

impl ThemePalette {
    pub fn resolve(mode: ThemeMode, system_dark: bool) -> (ResolvedTheme, Self) {
        let dark = match mode {
            ThemeMode::System => system_dark,
            ThemeMode::Light => false,
            ThemeMode::Dark => true,
        };
        let palette = if dark {
            Self {
                screen_bg: Color::from_rgb(0.14, 0.16, 0.20),
                screen_border: Color::from_rgb(0.36, 0.44, 0.58),
                screen_label: Color::from_rgb(0.78, 0.84, 0.92),
                card_bg: Color::from_rgba(0.18, 0.21, 0.27, 0.90),
                card_border: Color::from_rgb(0.42, 0.52, 0.66),
                selected_bg: Color::from_rgba(0.22, 0.38, 0.62, 0.48),
                selected_border: Color::from_rgb(0.42, 0.68, 1.0),
                drag_border: Color::from_rgb(0.48, 0.76, 1.0),
                dimmed_text: Color::from_rgba(0.72, 0.78, 0.88, 0.50),
            }
        } else {
            Self {
                screen_bg: Color::from_rgb(0.93, 0.95, 0.97),
                screen_border: Color::from_rgb(0.50, 0.60, 0.75),
                screen_label: Color::from_rgb(0.25, 0.30, 0.40),
                card_bg: Color::from_rgba(0.98, 0.99, 1.0, 0.85),
                card_border: Color::from_rgb(0.40, 0.50, 0.65),
                selected_bg: Color::from_rgba(0.45, 0.68, 0.95, 0.32),
                selected_border: Color::from_rgb(0.12, 0.38, 0.88),
                drag_border: Color::from_rgb(0.15, 0.42, 0.90),
                dimmed_text: Color::from_rgba(0.20, 0.25, 0.35, 0.45),
            }
        };
        (
            if dark {
                ResolvedTheme::Dark
            } else {
                ResolvedTheme::Light
            },
            palette,
        )
    }

    pub fn iced_theme(self) -> iced::Theme {
        if self.screen_bg.r < 0.5 {
            iced::Theme::Dark
        } else {
            iced::Theme::Light
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_mode_follows_system_and_manual_modes_override() {
        assert_eq!(
            ThemePalette::resolve(ThemeMode::System, true).0,
            ResolvedTheme::Dark
        );
        assert_eq!(
            ThemePalette::resolve(ThemeMode::System, false).0,
            ResolvedTheme::Light
        );
        assert_eq!(
            ThemePalette::resolve(ThemeMode::Light, true).0,
            ResolvedTheme::Light
        );
        assert_eq!(
            ThemePalette::resolve(ThemeMode::Dark, false).0,
            ResolvedTheme::Dark
        );
    }

    #[test]
    fn light_and_dark_palettes_differ_for_all_surfaces() {
        let (_, light) = ThemePalette::resolve(ThemeMode::Light, false);
        let (_, dark) = ThemePalette::resolve(ThemeMode::Dark, false);
        assert_ne!(light.screen_bg, dark.screen_bg);
        assert_ne!(light.screen_border, dark.screen_border);
        assert_ne!(light.screen_label, dark.screen_label);
        assert_ne!(light.card_bg, dark.card_bg);
        assert_ne!(light.card_border, dark.card_border);
        assert_ne!(light.selected_bg, dark.selected_bg);
        assert_ne!(light.selected_border, dark.selected_border);
        assert_ne!(light.drag_border, dark.drag_border);
        assert_eq!(light.iced_theme(), iced::Theme::Light);
        assert_eq!(dark.iced_theme(), iced::Theme::Dark);
    }

    #[test]
    fn scrollbar_colors_match_iced_scrollable_states() {
        for theme in [iced::Theme::Light, iced::Theme::Dark] {
            let palette = theme.extended_palette();
            let cases = [
                (ScrollbarState::Active, palette.background.strongest.color),
                (ScrollbarState::Hovered, palette.primary.strong.color),
                (ScrollbarState::Dragged, palette.primary.base.color),
            ];
            for (state, expected) in cases {
                let (track, thumb) = scrollbar_colors(&theme, state);
                assert_eq!(track, palette.background.weak.color);
                assert_eq!(thumb, expected);
            }
        }
        let (_, active) = scrollbar_colors(&iced::Theme::Light, ScrollbarState::Active);
        let (_, hovered) = scrollbar_colors(&iced::Theme::Light, ScrollbarState::Hovered);
        let (_, dragged) = scrollbar_colors(&iced::Theme::Light, ScrollbarState::Dragged);
        assert_ne!(active, hovered);
        assert_ne!(hovered, dragged);
    }
}
