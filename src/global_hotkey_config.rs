use crate::global_hotkey::{GlobalHotKeyConfig, HotKey, MOVE_FOREGROUND_ID, TOGGLE_ID};
use std::io;
use std::path::PathBuf;

pub fn path() -> PathBuf {
    let root = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    root.join("Window Move").join("settings.txt")
}

pub fn load() -> GlobalHotKeyConfig {
    let Ok(text) = std::fs::read_to_string(path()) else {
        return GlobalHotKeyConfig::default();
    };
    let defaults = GlobalHotKeyConfig::default();
    let mut config = defaults.clone();
    for line in text.lines() {
        let line = line.trim();
        if let Some(value) = line.strip_prefix("toggle=") {
            config.toggle = validate(value, TOGGLE_ID).flatten();
        } else if let Some(value) = line.strip_prefix("move_foreground=") {
            config.move_foreground = validate(value, MOVE_FOREGROUND_ID).flatten();
        }
    }
    config
}

pub fn save(toggle: Option<HotKey>, move_foreground: Option<HotKey>) -> io::Result<()> {
    let file = path();
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let config = GlobalHotKeyConfig {
        toggle,
        move_foreground,
    };
    let existing = std::fs::read_to_string(&file).unwrap_or_default();
    let mut lines: Vec<String> = existing
        .lines()
        .filter(|line| {
            !line.trim().starts_with("toggle=") && !line.trim().starts_with("move_foreground=")
        })
        .map(str::to_owned)
        .collect();
    lines.push(format!("toggle={}", config.to_storage()));
    lines.push(format!(
        "move_foreground={}",
        move_foreground.map_or_else(|| "off".into(), HotKey::to_storage)
    ));
    std::fs::write(file, lines.join("\n") + "\n")
}

pub fn validate(raw: &str, id: i32) -> Option<Option<HotKey>> {
    let normalized = GlobalHotKeyConfig::normalized(raw)?;
    let hotkey = if normalized == "off" {
        None
    } else {
        HotKey::parse(&normalized)
    };
    (id == TOGGLE_ID || id == MOVE_FOREGROUND_ID).then_some(hotkey)
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
