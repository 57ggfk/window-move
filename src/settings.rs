use crate::global_hotkey::{
    GlobalHotKeyConfig, HotKey, HIDE_FOREGROUND_ID, MOVE_FOREGROUND_ID, TOGGLE_ID,
};
use crate::layout::LayoutDirection;
use std::io;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ThemeMode {
    #[default]
    System,
    Light,
    Dark,
}

impl ThemeMode {
    fn parse(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "light" => Self::Light,
            "dark" => Self::Dark,
            _ => Self::System,
        }
    }

    pub(crate) fn storage(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum LanguageMode {
    #[default]
    System,
    SimplifiedChinese,
    TraditionalChinese,
    English,
}

impl LanguageMode {
    fn parse(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "zh-cn" => Self::SimplifiedChinese,
            "zh-tw" => Self::TraditionalChinese,
            "en" => Self::English,
            _ => Self::System,
        }
    }

    fn storage(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::SimplifiedChinese => "zh-cn",
            Self::TraditionalChinese => "zh-tw",
            Self::English => "en",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum StartupMode {
    #[default]
    Manual,
    Auto,
}

impl StartupMode {
    fn parse(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "auto" => Self::Auto,
            _ => Self::Manual,
        }
    }

    fn storage(self) -> &'static str {
        match self {
            Self::Manual => "manual",
            Self::Auto => "auto",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThumbnailMode {
    Large,
    Small,
    Compact,
}

impl ThumbnailMode {
    fn parse(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "small" => Self::Small,
            "compact" => Self::Compact,
            _ => Self::Large,
        }
    }

    fn storage(self) -> &'static str {
        match self {
            Self::Large => "large",
            Self::Small => "small",
            Self::Compact => "compact",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CloseAction {
    #[default]
    Tray,
    Exit,
}

impl CloseAction {
    pub fn storage(self) -> &'static str {
        match self {
            Self::Tray => "tray",
            Self::Exit => "exit",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PrivacyMode {
    #[default]
    Normal,
    Glass,
    Hidden,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    pub toggle: Option<HotKey>,
    pub toggle_enabled: bool,
    pub move_foreground: Option<HotKey>,
    pub move_foreground_enabled: bool,
    pub hide_foreground: Option<HotKey>,
    pub hide_foreground_enabled: bool,
    pub theme: ThemeMode,
    pub language: LanguageMode,
    pub startup: StartupMode,
    pub close_action: CloseAction,
    pub tray_hint_shown: bool,
    pub arrange: crate::templates::ArrangeOptions,
    pub ignore_rules: Vec<String>,
    pub privacy_mode: PrivacyMode,
    /// Frosted glass blur strength, 0 (clearest) to 100 (most private).
    pub glass_blur: u32,
    pub show_cross_screen_drag_thumbnail: bool,
    pub thumb: ThumbnailMode,
    pub direction: LayoutDirection,
}

impl Default for Settings {
    fn default() -> Self {
        let hotkeys = GlobalHotKeyConfig::default();
        Self {
            toggle: hotkeys.toggle,
            toggle_enabled: true,
            move_foreground: hotkeys.move_foreground,
            move_foreground_enabled: true,
            hide_foreground: hotkeys.hide_foreground,
            hide_foreground_enabled: true,
            theme: ThemeMode::System,
            language: LanguageMode::System,
            startup: StartupMode::Manual,
            close_action: CloseAction::default(),
            tray_hint_shown: false,
            arrange: Default::default(),
            ignore_rules: Vec::new(),
            privacy_mode: PrivacyMode::Normal,
            glass_blur: crate::win32::GLASS_BLUR_DEFAULT,
            show_cross_screen_drag_thumbnail: false,
            thumb: ThumbnailMode::Large,
            direction: LayoutDirection::Auto,
        }
    }
}

impl Settings {
    pub fn parse(text: &str) -> Self {
        let mut settings = Self::default();
        let mut private = false;
        let mut frosted_glass = false;
        for line in text.lines() {
            let line = line.trim();
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let value = value.trim();
            match key.trim() {
                "toggle" => {
                    if let Some(parsed) = parse_hotkey(value, TOGGLE_ID) {
                        settings.toggle = parsed;
                    }
                }
                "toggle_enabled" => {
                    if let Some(enabled) = parse_bool(value) {
                        settings.toggle_enabled = enabled;
                    }
                }
                "move_foreground" => {
                    if let Some(parsed) = parse_hotkey(value, MOVE_FOREGROUND_ID) {
                        settings.move_foreground = parsed;
                    }
                }
                "move_foreground_enabled" => {
                    if let Some(enabled) = parse_bool(value) {
                        settings.move_foreground_enabled = enabled;
                    }
                }
                "hide_foreground" => {
                    if let Some(parsed) = parse_hotkey(value, HIDE_FOREGROUND_ID) {
                        settings.hide_foreground = parsed;
                    }
                }
                "hide_foreground_enabled" => {
                    if let Some(enabled) = parse_bool(value) {
                        settings.hide_foreground_enabled = enabled;
                    }
                }
                "theme" => settings.theme = ThemeMode::parse(value),
                "language" => settings.language = LanguageMode::parse(value),
                "startup" => settings.startup = StartupMode::parse(value),
                "close_action" => {
                    settings.close_action = if value.eq_ignore_ascii_case("exit") {
                        CloseAction::Exit
                    } else {
                        CloseAction::Tray
                    };
                }
                "tray_hint_shown" => settings.tray_hint_shown = value.eq_ignore_ascii_case("true"),
                "arrange_maximized" => {
                    settings.arrange.maximized = parse_bool(value).unwrap_or_default()
                }
                "arrange_minimized" => {
                    settings.arrange.minimized = parse_bool(value).unwrap_or_default()
                }
                "ignore_rules" | "exclude_rules" => {
                    settings.ignore_rules =
                        crate::ignore::serialize_rules(&crate::ignore::parse_rules(value));
                }
                "privacy_mode" => private = value.eq_ignore_ascii_case("true"),
                "frosted_glass" => frosted_glass = value.eq_ignore_ascii_case("true"),
                "glass_blur" => {
                    if let Ok(parsed) = value.parse::<u32>() {
                        settings.glass_blur = parsed
                            .clamp(crate::win32::GLASS_BLUR_MIN, crate::win32::GLASS_BLUR_MAX);
                    }
                }
                "show_cross_screen_drag_thumbnail" => {
                    settings.show_cross_screen_drag_thumbnail = parse_bool(value).unwrap_or(false);
                }
                "thumb_mode" => settings.thumb = ThumbnailMode::parse(value),
                "layout_direction" => {
                    settings.direction = match value.to_ascii_lowercase().as_str() {
                        "portrait" => LayoutDirection::Portrait,
                        _ => LayoutDirection::Auto,
                    };
                }
                _ => {}
            }
        }
        // Older builds understand only privacy_mode. Both protected choices
        // serialize as true so a downgrade always stops capture.
        settings.privacy_mode = match (private, frosted_glass) {
            (true, true) => PrivacyMode::Glass,
            (true, false) => PrivacyMode::Hidden,
            (false, _) => PrivacyMode::Normal,
        };
        settings
    }

    pub fn serialize(&self) -> String {
        let hotkeys = GlobalHotKeyConfig {
            toggle: self.toggle,
            move_foreground: self.move_foreground,
            hide_foreground: self.hide_foreground,
        };
        format!(
            "toggle={}\ntoggle_enabled={}\nmove_foreground={}\nmove_foreground_enabled={}\n\
             hide_foreground={}\nhide_foreground_enabled={}\ntheme={}\nlanguage={}\nstartup={}\n\
             arrange_maximized={}\narrange_minimized={}\n\
             close_action={}\ntray_hint_shown={}\nignore_rules={}\nprivacy_mode={}\n\
             frosted_glass={}\nglass_blur={}\nshow_cross_screen_drag_thumbnail={}\n\
             thumb_mode={}\nlayout_direction={}\n",
            hotkeys.to_storage(),
            self.toggle_enabled,
            self.move_foreground
                .map_or_else(|| "off".into(), HotKey::to_storage),
            self.move_foreground_enabled,
            self.hide_foreground
                .map_or_else(|| "off".into(), HotKey::to_storage),
            self.hide_foreground_enabled,
            self.theme.storage(),
            self.language.storage(),
            self.startup.storage(),
            self.arrange.maximized,
            self.arrange.minimized,
            self.close_action.storage(),
            self.tray_hint_shown,
            self.ignore_rules.join(";"),
            self.privacy_mode != PrivacyMode::Normal,
            self.privacy_mode == PrivacyMode::Glass,
            self.glass_blur,
            self.show_cross_screen_drag_thumbnail,
            self.thumb.storage(),
            match self.direction {
                LayoutDirection::Auto => "auto",
                LayoutDirection::Portrait => "portrait",
            },
        )
    }
}

fn parse_bool(raw: &str) -> Option<bool> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}

fn parse_hotkey(raw: &str, id: i32) -> Option<Option<HotKey>> {
    let normalized = GlobalHotKeyConfig::normalized(raw)?;
    let parsed = if normalized == "off" {
        None
    } else {
        HotKey::parse(&normalized)
    };
    (id == TOGGLE_ID || id == MOVE_FOREGROUND_ID || id == HIDE_FOREGROUND_ID).then_some(parsed)
}

pub fn path() -> PathBuf {
    let root = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    root.join("Window Move").join("settings.txt")
}

pub fn load() -> Settings {
    let Ok(text) = std::fs::read_to_string(path()) else {
        return Settings::default();
    };
    Settings::parse(&text)
}

pub fn save(settings: &Settings) -> io::Result<()> {
    let file = path();
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let temp = file.with_extension("txt.tmp");
    if let Err(error) = std::fs::write(&temp, settings.serialize()) {
        let _ = std::fs::remove_file(&temp);
        return Err(error);
    }
    if let Err(error) = std::fs::rename(&temp, &file) {
        let _ = std::fs::remove_file(&temp);
        return Err(error);
    }
    Ok(())
}

pub fn validate(raw: &str, id: i32) -> Option<Option<HotKey>> {
    let normalized = GlobalHotKeyConfig::normalized(raw)?;
    let hotkey = if normalized == "off" {
        None
    } else {
        HotKey::parse(&normalized)
    };
    (id == TOGGLE_ID || id == MOVE_FOREGROUND_ID || id == HIDE_FOREGROUND_ID).then_some(hotkey)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drag_thumbnail_defaults_to_hidden_and_round_trips_with_old_settings() {
        let legacy = "privacy_mode=true\nfrosted_glass=true\nglass_blur=250\n";
        for (value, show) in [
            ("", false),
            ("show_cross_screen_drag_thumbnail=1", false),
            ("show_cross_screen_drag_thumbnail=off", false),
            ("show_cross_screen_drag_thumbnail=FALSE", false),
            ("show_cross_screen_drag_thumbnail= True ", true),
        ] {
            let settings = Settings::parse(&format!("{legacy}{value}"));
            assert_eq!(settings.privacy_mode, PrivacyMode::Glass);
            assert_eq!(settings.glass_blur, 100);
            let stored = settings.serialize();
            assert!(stored.contains(&format!("show_cross_screen_drag_thumbnail={show}\n")));
            assert_eq!(Settings::parse(&stored), settings);
        }
    }

    #[test]
    fn close_action_defaults_for_legacy_files_and_round_trips_independently() {
        for text in ["", "theme=dark\nstartup=auto", "close_action=other"] {
            let stored = Settings::parse(text).serialize();
            assert!(stored.contains("close_action=tray\n"), "{stored}");
            assert!(stored.contains("tray_hint_shown=false\n"));
        }
        let saved = Settings::parse(
            "toggle=off\nstartup=auto\nclose_action= EXIT \ntray_hint_shown=true\n",
        );
        assert!(saved.serialize().contains("close_action=exit\n"));
        assert!(saved.serialize().contains("tray_hint_shown=true\n"));
        assert_eq!(saved.toggle, None);
        assert_eq!(saved.startup, StartupMode::Auto);
        assert_eq!(Settings::parse(&saved.serialize()), saved);
    }

    #[test]
    fn arrange_settings_default_to_skip_and_round_trip_independently() {
        for (text, max, min) in [
            ("", false, false),
            (
                "arrange_maximized=invalid\narrange_minimized=invalid",
                false,
                false,
            ),
            ("arrange_maximized=true", true, false),
            ("arrange_minimized=true", false, true),
            ("arrange_maximized=true\narrange_minimized=true", true, true),
        ] {
            let settings = Settings::parse(text);
            assert!(settings
                .serialize()
                .contains(&format!("arrange_maximized={max}\n")));
            assert!(settings
                .serialize()
                .contains(&format!("arrange_minimized={min}\n")));
            assert_eq!(Settings::parse(&settings.serialize()), settings);
        }
    }

    #[test]
    fn defaults_are_stable_and_round_trip() {
        let defaults = Settings::default();
        assert_eq!(defaults.toggle, HotKey::parse("ctrl+alt+space"));
        assert!(defaults.toggle_enabled);
        assert_eq!(defaults.move_foreground, HotKey::parse("ctrl+alt+m"));
        assert!(defaults.move_foreground_enabled);
        assert_eq!(defaults.hide_foreground, None);
        assert!(defaults.hide_foreground_enabled);
        assert_eq!(defaults.theme, ThemeMode::System);
        assert_eq!(defaults.language, LanguageMode::System);
        assert_eq!(defaults.startup, StartupMode::Manual);
        assert_eq!(defaults.privacy_mode, PrivacyMode::Normal);
        assert_eq!(defaults.thumb, ThumbnailMode::Large);
        assert_eq!(defaults.direction, LayoutDirection::Auto);
        assert_eq!(Settings::parse(&defaults.serialize()), defaults);
        assert!(!defaults.serialize().contains("rect="));
        assert!(!defaults.serialize().contains("preview"));
    }

    #[test]
    fn invalid_and_unknown_values_fall_back_to_defaults() {
        let text = "toggle=invalid\nmove_foreground=ctrl+alt+m\nhide_foreground=invalid\ntheme=neon\nlanguage=ja\nstartup=always\nexclude_rules=notepad; ; calc\nthumb_mode=huge\nlayout_direction=grid\nunknown=ignored\n";
        let parsed = Settings::parse(text);
        assert_eq!(parsed.toggle, HotKey::parse("ctrl+alt+space"));
        assert_eq!(parsed.hide_foreground, None);
        assert_eq!(parsed.theme, ThemeMode::System);
        assert_eq!(parsed.language, LanguageMode::System);
        assert_eq!(parsed.startup, StartupMode::Manual);
        assert!(parsed.ignore_rules.is_empty());
        assert_eq!(parsed.thumb, ThumbnailMode::Large);
        assert_eq!(parsed.direction, LayoutDirection::Auto);
    }

    #[test]
    fn parses_custom_preferences() {
        let text = "theme=dark\nlanguage=zh-tw\nstartup=auto\nhide_foreground=ctrl+alt+j\nexclude_rules=PROGRAM:Notepad.EXE; title:Secret; invalid\nprivacy_mode=true\nthumb_mode=compact\nlayout_direction=portrait\n";
        let parsed = Settings::parse(text);
        assert_eq!(parsed.theme, ThemeMode::Dark);
        assert_eq!(parsed.language, LanguageMode::TraditionalChinese);
        assert_eq!(parsed.startup, StartupMode::Auto);
        assert_eq!(parsed.hide_foreground, HotKey::parse("ctrl+alt+j"));
        assert_eq!(
            parsed.ignore_rules,
            vec!["program:notepad.exe", "title:secret"]
        );
        assert_eq!(parsed.privacy_mode, PrivacyMode::Hidden);
        assert_eq!(parsed.thumb, ThumbnailMode::Compact);
        assert_eq!(parsed.direction, LayoutDirection::Portrait);
        assert_eq!(Settings::parse(&parsed.serialize()), parsed);
    }

    #[test]
    fn only_explicit_glass_opt_in_enables_frosted_capture() {
        for old in [
            "privacy_mode=true",
            "privacy_mode=true\nfrosted_glass=invalid",
        ] {
            assert_eq!(Settings::parse(old).privacy_mode, PrivacyMode::Hidden);
        }
        let glass = Settings::parse("frosted_glass=true\nprivacy_mode=true");
        assert_eq!(glass.privacy_mode, PrivacyMode::Glass);
        assert!(glass.serialize().contains("privacy_mode=true\n"));
        assert_eq!(Settings::parse(&glass.serialize()), glass);
        assert_eq!(
            Settings::parse("privacy_mode=false").privacy_mode,
            PrivacyMode::Normal
        );
    }

    #[test]
    fn glass_blur_round_trips_clamps_and_defaults() {
        use crate::win32::{GLASS_BLUR_DEFAULT, GLASS_BLUR_MAX, GLASS_BLUR_MIN};
        assert_eq!(GLASS_BLUR_DEFAULT, 50);
        assert_eq!(Settings::parse("").glass_blur, GLASS_BLUR_DEFAULT);
        assert_eq!(Settings::default().glass_blur, GLASS_BLUR_DEFAULT);
        for (text, expected) in [
            ("glass_blur=0", GLASS_BLUR_MIN),
            ("glass_blur=40", 40),
            ("glass_blur=100", GLASS_BLUR_MAX),
            ("glass_blur= 55 ", 55),
            ("glass_blur=250", GLASS_BLUR_MAX),
            ("glass_blur=invalid", GLASS_BLUR_DEFAULT),
            ("glass_blur=-1", GLASS_BLUR_DEFAULT),
            ("glass_blur=", GLASS_BLUR_DEFAULT),
        ] {
            let saved = Settings::parse(text);
            assert_eq!(saved.glass_blur, expected, "{text}");
            assert!(saved
                .serialize()
                .contains(&format!("glass_blur={expected}\n")));
            assert_eq!(Settings::parse(&saved.serialize()), saved);
        }
    }

    #[test]
    fn validation_accepts_disabled_and_normalized_bindings() {
        assert_eq!(validate("off", TOGGLE_ID), Some(None));
        assert_eq!(
            validate("ctrl+alt+m", MOVE_FOREGROUND_ID),
            Some(HotKey::parse("ctrl+alt+m"))
        );
        assert_eq!(validate("ctrl+unknown", MOVE_FOREGROUND_ID), None);
        assert_eq!(validate("CTRL+ALT+M", MOVE_FOREGROUND_ID), None);
    }

    #[test]
    fn hotkey_enabled_flags_default_true_and_round_trip_independently() {
        let legacy = Settings::parse(
            "toggle=ctrl+alt+space\nmove_foreground=ctrl+alt+m\nhide_foreground=ctrl+alt+j\n",
        );
        assert!(legacy.toggle_enabled);
        assert!(legacy.move_foreground_enabled);
        assert!(legacy.hide_foreground_enabled);

        let disabled = Settings::parse(
            "toggle=ctrl+alt+space\ntoggle_enabled=false\nmove_foreground=ctrl+alt+m\nmove_foreground_enabled=true\nhide_foreground=ctrl+alt+j\nhide_foreground_enabled=false\n",
        );
        assert!(!disabled.toggle_enabled);
        assert_eq!(disabled.toggle, HotKey::parse("ctrl+alt+space"));
        assert!(disabled.move_foreground_enabled);
        assert!(!disabled.hide_foreground_enabled);
        assert_eq!(disabled.hide_foreground, HotKey::parse("ctrl+alt+j"));
        let serialized = disabled.serialize();
        assert!(serialized.contains("toggle_enabled=false\n"));
        assert!(serialized.contains("move_foreground_enabled=true\n"));
        assert!(serialized.contains("hide_foreground_enabled=false\n"));
        assert_eq!(Settings::parse(&serialized), disabled);

        let invalid = Settings::parse(
            "toggle_enabled=maybe\nmove_foreground_enabled=\nhide_foreground_enabled=1\n",
        );
        assert!(invalid.toggle_enabled);
        assert!(invalid.move_foreground_enabled);
        assert!(invalid.hide_foreground_enabled);
    }

    #[test]
    fn migrates_legacy_exclude_rules_to_ignore_rules() {
        let parsed = Settings::parse(
            "exclude_rules=PROGRAM:Notepad.EXE; title:Secret; window:Editor.EXE|Draft Title",
        );
        assert_eq!(
            parsed.ignore_rules,
            vec![
                "program:notepad.exe",
                "title:secret",
                "window:editor.exe|draft title"
            ]
        );
        let serialized = parsed.serialize();
        assert!(serialized.contains(
            "ignore_rules=program:notepad.exe;title:secret;window:editor.exe|draft title\n"
        ));
        assert!(!serialized.contains("exclude_rules="));
        assert_eq!(Settings::parse(&serialized), parsed);
    }
}
