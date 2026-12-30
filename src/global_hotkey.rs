use iced::keyboard::{
    key::{Named, Physical},
    Key, Location, Modifiers,
};
use std::fmt;

pub const TOGGLE_ID: i32 = 1;
pub const MOVE_FOREGROUND_ID: i32 = 2;
pub const HIDE_FOREGROUND_ID: i32 = 3;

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
        let mut parts: Vec<String> = Vec::new();
        if self.ctrl {
            parts.push("ctrl".into());
        }
        if self.alt {
            parts.push("alt".into());
        }
        if self.shift {
            parts.push("shift".into());
        }
        if self.win {
            parts.push("win".into());
        }
        parts.push(key_name(self.key).unwrap_or_else(|| "unknown".into()));
        parts.join("+")
    }

    pub fn from_press(
        key: &Key,
        physical: Physical,
        location: Location,
        modifiers: Modifiers,
    ) -> Option<Self> {
        if modifiers.is_empty() || location == Location::Numpad {
            return None;
        }
        let key = match key.as_ref() {
            Key::Named(named) => SPECIAL.iter().find(|item| item.0 == named)?.1,
            Key::Character(value) => match physical {
                Physical::Code(code) => crate::win32::character_vk(code)?,
                Physical::Unidentified(_) if value.len() == 1 => vk_from_name(value)?,
                _ => return None,
            },
            _ => return None,
        };
        Some(Self {
            ctrl: modifiers.control(),
            alt: modifiers.alt(),
            shift: modifiers.shift(),
            win: modifiers.logo(),
            key,
        })
    }

    // Reject known Windows/Shell shortcuts during recording only. Other
    // conflicts depend on the current desktop and are checked by RegisterHotKey.
    pub fn reserved(self) -> bool {
        let key = self.key;
        if key == 0x7b // F12 is reserved for the debugger
            || (self.alt && matches!(key, 0x09 | 0x1b | 0x73)) // Tab, Esc, F4
            || (self.ctrl && key == 0x1b)
            || (self.ctrl && self.alt && key == 0x2e)
            || (self.alt && !self.ctrl && !self.win && key == 0x20)
        {
            return true;
        }
        if !self.win {
            return false;
        }
        match (self.ctrl, self.alt, self.shift) {
            (false, false, false) => {
                matches!(key, 0x09 | 0x0d | 0x20 | 0x24..=0x28 | 0x30..=0x39 | 0x70)
                    || b"ABCDEFGHIJKLMNOPQRSTUVWXYZ".contains(&(key as u8))
            }
            (false, false, true) => matches!(key, 0x20 | 0x25 | 0x27 | 0x30..=0x39 | 0x4d | 0x53),
            (true, false, false) => matches!(key, 0x25 | 0x27 | 0x30..=0x39 | 0x44 | 0x73),
            _ => false,
        }
    }

    pub fn caps(self) -> Vec<String> {
        let mut caps = modifier_caps(self.ctrl, self.alt, self.shift, self.win);
        let label = SPECIAL.iter().find(|item| item.1 == self.key).map_or_else(
            || char::from(self.key as u8).to_string(),
            |item| item.3.to_owned(),
        );
        caps.push(label);
        caps
    }

    // Use a different Win32 id for each chord. A replacement can be registered
    // before the old key is released, and stale messages retain their old id.
    pub fn registration_id(self) -> i32 {
        ((self.flags() as i32 & 0xf) << 8) | i32::from(self.key)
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
        formatter.write_str(&self.caps().join(" + "))
    }
}

pub fn modifier_caps(ctrl: bool, alt: bool, shift: bool, win: bool) -> Vec<String> {
    [(ctrl, "Ctrl"), (alt, "Alt"), (shift, "Shift"), (win, "Win")]
        .into_iter()
        .filter(|(set, _)| *set)
        .map(|(_, name)| name.to_owned())
        .collect()
}

// Named key, Windows VK, legacy settings token and keycap.
const SPECIAL: &[(Named, u16, &str, &str)] = &[
    (Named::Space, 0x20, "space", "Space"),
    (Named::Enter, 0x0d, "enter", "Enter"),
    (Named::Tab, 0x09, "tab", "Tab"),
    (Named::Backspace, 0x08, "backspace", "Backspace"),
    (Named::Escape, 0x1b, "escape", "Esc"),
    (Named::Home, 0x24, "home", "Home"),
    (Named::End, 0x23, "end", "End"),
    (Named::PageUp, 0x21, "pageup", "PgUp"),
    (Named::PageDown, 0x22, "pagedown", "PgDn"),
    (Named::Insert, 0x2d, "insert", "Insert"),
    (Named::Delete, 0x2e, "delete", "Delete"),
    (Named::ArrowLeft, 0x25, "left", "Left"),
    (Named::ArrowUp, 0x26, "up", "Up"),
    (Named::ArrowRight, 0x27, "right", "Right"),
    (Named::ArrowDown, 0x28, "down", "Down"),
    (Named::F1, 0x70, "f1", "F1"),
    (Named::F2, 0x71, "f2", "F2"),
    (Named::F3, 0x72, "f3", "F3"),
    (Named::F4, 0x73, "f4", "F4"),
    (Named::F5, 0x74, "f5", "F5"),
    (Named::F6, 0x75, "f6", "F6"),
    (Named::F7, 0x76, "f7", "F7"),
    (Named::F8, 0x77, "f8", "F8"),
    (Named::F9, 0x78, "f9", "F9"),
    (Named::F10, 0x79, "f10", "F10"),
    (Named::F11, 0x7a, "f11", "F11"),
    (Named::F12, 0x7b, "f12", "F12"),
];

fn vk_from_name(name: &str) -> Option<u16> {
    if let [byte] = name.as_bytes() {
        return byte
            .is_ascii_alphanumeric()
            .then(|| u16::from(byte.to_ascii_uppercase()));
    }
    SPECIAL
        .iter()
        .find(|entry| entry.2 == name)
        .map(|entry| entry.1)
}

fn key_name(vk: u16) -> Option<String> {
    if let Some(entry) = SPECIAL.iter().find(|entry| entry.1 == vk) {
        return Some(entry.2.to_owned());
    }
    let byte = u8::try_from(vk).ok()?;
    byte.is_ascii_alphanumeric()
        .then(|| char::from(byte.to_ascii_lowercase()).to_string())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GlobalHotKeyConfig {
    pub toggle: Option<HotKey>,
    pub move_foreground: Option<HotKey>,
    pub hide_foreground: Option<HotKey>,
}

impl Default for GlobalHotKeyConfig {
    fn default() -> Self {
        Self {
            toggle: HotKey::parse("ctrl+alt+space"),
            move_foreground: HotKey::parse("ctrl+alt+m"),
            hide_foreground: None,
        }
    }
}

impl GlobalHotKeyConfig {
    pub fn to_storage(&self) -> String {
        self.toggle.map_or_else(|| "off".into(), HotKey::to_storage)
    }

    pub fn normalized(raw: &str) -> Option<String> {
        let trimmed = raw.trim();
        if trimmed != trimmed.to_ascii_lowercase() {
            return None;
        }
        if matches!(trimmed, "" | "off" | "disabled") {
            return Some("off".into());
        }
        let parsed = HotKey::parse(trimmed)?;
        let canonical = parsed.to_storage();
        let normalized_input = trimmed
            .to_ascii_lowercase()
            .split('+')
            .map(str::trim)
            .collect::<Vec<_>>()
            .join("+");
        if canonical != normalized_input {
            return None;
        }
        Some(canonical)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HotKeyEvent {
    Show,
    Pressed {
        id: i32,
        generation: u64,
        foreground: Option<crate::model::WindowTarget>,
        cursor: Option<(i32, i32)>,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_round_trips_valid_bindings() {
        let default = GlobalHotKeyConfig::default();
        assert_eq!(default.to_storage(), "ctrl+alt+space");
        assert_eq!(default.toggle.unwrap().flags(), 0x0001 | 0x0002 | 0x4000);
        assert_eq!(default.move_foreground.unwrap().to_storage(), "ctrl+alt+m");
        let win = HotKey::parse("Win+Shift+F12").unwrap();
        assert!(win.win && win.shift && win.key == 0x7b);
        assert_eq!(win.to_storage(), "shift+win+f12");
    }

    #[test]
    fn recorder_maps_supported_keys_and_rejects_unsafe_or_unrepresentable_chords() {
        use iced::keyboard::key::{Code, NativeCode};
        let physical = Physical::Unidentified(NativeCode::Unidentified);
        for (named, vk, token, cap) in SPECIAL {
            let key = HotKey::from_press(
                &Key::Named(*named),
                physical,
                Location::Standard,
                Modifiers::CTRL,
            )
            .unwrap();
            assert_eq!(key.key, *vk);
            assert_eq!(key.to_storage(), format!("ctrl+{token}"));
            assert_eq!(HotKey::parse(&key.to_storage()), Some(key));
            assert_eq!(key.to_string(), format!("Ctrl + {cap}"));
        }
        for raw in [
            "alt+tab",
            "ctrl+alt+delete",
            "ctrl+shift+escape",
            "win+l",
            "alt+f4",
            "win+d",
            "ctrl+f12",
        ] {
            assert!(HotKey::parse(raw).unwrap().reserved(), "{raw}");
        }
        for raw in [
            "ctrl+alt+space",
            "ctrl+f",
            "ctrl+win+f8",
            "ctrl+shift+m",
            "ctrl+delete",
        ] {
            assert!(!HotKey::parse(raw).unwrap().reserved(), "{raw}");
        }
        for (value, location, modifiers) in [
            ("a", Location::Standard, Modifiers::empty()),
            ("1", Location::Numpad, Modifiers::CTRL),
            ("漢", Location::Standard, Modifiers::CTRL),
            ("!", Location::Standard, Modifiers::ALT),
        ] {
            assert!(HotKey::from_press(
                &Key::Character(value.into()),
                physical,
                location,
                modifiers
            )
            .is_none());
        }
        let digit = HotKey::from_press(
            &Key::Character("&".into()),
            Physical::Code(Code::Digit1),
            Location::Standard,
            Modifiers::LOGO | Modifiers::CTRL,
        )
        .unwrap();
        assert_eq!(digit.to_storage(), "ctrl+win+1");
    }

    #[test]
    fn rejects_invalid_bindings_and_supports_disabled() {
        assert_eq!(GlobalHotKeyConfig::normalized("space"), None);
        assert_eq!(GlobalHotKeyConfig::normalized("ctrl+unknown"), None);
        assert_eq!(GlobalHotKeyConfig::normalized("ctrl+a+b"), None);
        assert_eq!(GlobalHotKeyConfig::normalized("off"), Some("off".into()));
        assert_eq!(GlobalHotKeyConfig::normalized(""), Some("off".into()));
        assert_eq!(
            GlobalHotKeyConfig::normalized("ctrl+alt+space"),
            Some("ctrl+alt+space".into())
        );
        assert_eq!(GlobalHotKeyConfig::normalized("CTRL+ALT+SPACE"), None);
    }
}
