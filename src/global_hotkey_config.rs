use crate::global_hotkey::{GlobalHotKeyConfig, HotKey};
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
    let line = text
        .lines()
        .find_map(|line| line.trim().strip_prefix("toggle="));
    match line {
        Some(value) => GlobalHotKeyConfig::parse(value),
        None => GlobalHotKeyConfig::default(),
    }
}

pub fn save(toggle: Option<HotKey>) -> io::Result<()> {
    let file = path();
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let config = GlobalHotKeyConfig { toggle };
    std::fs::write(file, format!("toggle={}\n", config.to_storage()))
}
