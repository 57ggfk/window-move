use std::fmt;

pub const TOGGLE_ID: i32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HotKey {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub win: bool,
    pub key: u16,
}

impl HotKey {
    pub fn parse(input: &str) -> Option<Self> {
        let mut ctrl = false;
        let mut alt = false;
        let mut shift = false;
        let mut win = false;
        let mut key: Option<u16> = None;
        for part in input.split('+') {
            let token = part.trim().to_ascii_lowercase();
            match token.as_str() {
                "ctrl" | "control" => ctrl = true,
                "alt" => alt = true,
                "shift" => shift = true,
                "win" | "super" | "meta" => win = true,
                _ => {
                    if key.is_some() {
                        return None;
                    }
                    key = Some(vk_from_name(&token)?);
                }
            }
        }
        let key = key?;
        if !ctrl && !alt && !shift && !win {
            return None;
        }
        Some(Self {
            ctrl,
            alt,
            shift,
            win,
            key,
        })
    }

    pub fn to_storage(self) -> String {
        let mut parts = Vec::new();
        if self.ctrl {
            parts.push("ctrl");
        }
        if self.alt {
            parts.push("alt");
        }
        if self.shift {
            parts.push("shift");
        }
        if self.win {
            parts.push("win");
        }
        parts.push(key_name(self.key).unwrap_or("unknown"));
        parts.join("+")
    }

    pub fn flags(self) -> u32 {
        const MOD_ALT: u32 = 0x0001;
        const MOD_CONTROL: u32 = 0x0002;
        const MOD_SHIFT: u32 = 0x0004;
        const MOD_WIN: u32 = 0x0008;
        const MOD_NOREPEAT: u32 = 0x4000;
        let mut flags = MOD_NOREPEAT;
        if self.alt {
            flags |= MOD_ALT;
        }
        if self.ctrl {
            flags |= MOD_CONTROL;
        }
        if self.shift {
            flags |= MOD_SHIFT;
        }
        if self.win {
            flags |= MOD_WIN;
        }
        flags
    }
}

impl fmt::Display for HotKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.to_storage())
    }
}

fn vk_from_name(name: &str) -> Option<u16> {
    const SPECIAL: &[(&str, u16)] = &[
        ("space", 0x20),
        ("enter", 0x0d),
        ("tab", 0x09),
        ("backspace", 0x08),
        ("escape", 0x1b),
        ("home", 0x24),
        ("end", 0x23),
        ("pageup", 0x21),
        ("pagedown", 0x22),
        ("insert", 0x2d),
        ("delete", 0x2e),
        ("left", 0x25),
        ("up", 0x26),
        ("right", 0x27),
        ("down", 0x28),
        ("f1", 0x70),
        ("f2", 0x71),
        ("f3", 0x72),
        ("f4", 0x73),
        ("f5", 0x74),
        ("f6", 0x75),
        ("f7", 0x76),
        ("f8", 0x77),
        ("f9", 0x78),
        ("f10", 0x79),
        ("f11", 0x7a),
        ("f12", 0x7b),
    ];
    if let Some((_, vk)) = SPECIAL.iter().find(|(candidate, _)| *candidate == name) {
        return Some(*vk);
    }
    let bytes = name.as_bytes();
    if bytes.len() == 1 && bytes[0].is_ascii_alphanumeric() {
        return Some(bytes[0].to_ascii_uppercase() as u16);
    }
    None
}

fn key_name(vk: u16) -> Option<&'static str> {
    const SPECIAL: &[(u16, &str)] = &[
        (0x20, "space"),
        (0x0d, "enter"),
        (0x09, "tab"),
        (0x08, "backspace"),
        (0x1b, "escape"),
        (0x24, "home"),
        (0x23, "end"),
        (0x21, "pageup"),
        (0x22, "pagedown"),
        (0x2d, "insert"),
        (0x2e, "delete"),
        (0x25, "left"),
        (0x26, "up"),
        (0x27, "right"),
        (0x28, "down"),
        (0x70, "f1"),
        (0x71, "f2"),
        (0x72, "f3"),
        (0x73, "f4"),
        (0x74, "f5"),
        (0x75, "f6"),
        (0x76, "f7"),
        (0x77, "f8"),
        (0x78, "f9"),
        (0x79, "f10"),
        (0x7a, "f11"),
        (0x7b, "f12"),
    ];
    if let Some((_, name)) = SPECIAL.iter().find(|(candidate, _)| *candidate == vk) {
        return Some(name);
    }
    None
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GlobalHotKeyConfig {
    pub toggle: Option<HotKey>,
}

impl Default for GlobalHotKeyConfig {
    fn default() -> Self {
        Self {
            toggle: HotKey::parse("ctrl+alt+space"),
        }
    }
}

impl GlobalHotKeyConfig {
    pub fn parse(raw: &str) -> Self {
        match raw.trim() {
            "" | "off" | "disabled" => Self { toggle: None },
            value => Self {
                toggle: HotKey::parse(value),
            },
        }
    }

    pub fn to_storage(&self) -> String {
        self.toggle.map_or_else(|| "off".into(), HotKey::to_storage)
    }

    pub fn is_valid(raw: &str) -> bool {
        matches!(raw.trim(), "" | "off" | "disabled") || HotKey::parse(raw).is_some()
    }
}

mod channel {
    use iced::futures::channel::mpsc::{self, Sender};
    use std::sync::Mutex;

    static TOGGLE_SENDER: Mutex<Option<Sender<()>>> = Mutex::new(None);

    pub fn set_sender(sender: Sender<()>) {
        if let Ok(mut guard) = TOGGLE_SENDER.lock() {
            *guard = Some(sender);
        }
    }

    pub fn take_sender() -> Option<Sender<()>> {
        TOGGLE_SENDER.lock().ok().and_then(|mut guard| guard.take())
    }

    pub fn channel() -> (Sender<()>, mpsc::Receiver<()>) {
        mpsc::channel(8)
    }
}

pub use channel::{channel, set_sender, take_sender};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_round_trips_valid_bindings() {
        let default = GlobalHotKeyConfig::default();
        assert_eq!(default.to_storage(), "ctrl+alt+space");
        assert_eq!(default.toggle.unwrap().flags(), 0x0001 | 0x0002 | 0x4000);
        let win = HotKey::parse("Win+Shift+F12").unwrap();
        assert!(win.win && win.shift && win.key == 0x7b);
        assert_eq!(win.to_storage(), "shift+win+f12");
    }

    #[test]
    fn rejects_invalid_bindings_and_supports_disabled() {
        assert!(!GlobalHotKeyConfig::is_valid("space"));
        assert!(!GlobalHotKeyConfig::is_valid("ctrl+unknown"));
        assert!(!GlobalHotKeyConfig::is_valid("ctrl+a+b"));
        assert_eq!(GlobalHotKeyConfig::parse("off").toggle, None);
        assert_eq!(GlobalHotKeyConfig::parse("").to_storage(), "off");
    }
}
