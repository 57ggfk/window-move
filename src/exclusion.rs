use crate::model::WindowInfo;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum ExclusionRule {
    Program(String),
    Title(String),
}

impl ExclusionRule {
    pub fn parse(raw: &str) -> Option<Self> {
        let (kind, value) = raw.trim().split_once(':')?;
        let value = value.trim().to_ascii_lowercase();
        if value.is_empty() {
            return None;
        }
        match kind.trim().to_ascii_lowercase().as_str() {
            "program" => Some(Self::Program(value)),
            "title" => Some(Self::Title(value)),
            _ => None,
        }
    }

    pub fn matches(self, win: &WindowInfo) -> bool {
        match self {
            Self::Program(needle) => win.program.to_ascii_lowercase().contains(&needle),
            Self::Title(needle) => win.title.to_ascii_lowercase().contains(&needle),
        }
    }
}

pub fn parse_rules(raw: &str) -> Vec<ExclusionRule> {
    raw.split(';').filter_map(ExclusionRule::parse).collect()
}

pub fn is_excluded(win: &WindowInfo, rules: &[ExclusionRule]) -> bool {
    rules.iter().any(|rule| rule.clone().matches(win))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Rect, WindowState};

    fn win(program: &str, title: &str) -> WindowInfo {
        WindowInfo {
            hwnd: 1,
            pid: 1,
            title: title.into(),
            program: program.into(),
            screen: 0,
            rect: Rect::default(),
            state: WindowState::Normal,
            topmost: false,
        }
    }

    #[test]
    fn parses_rules_and_ignores_invalid_entries() {
        let rules = parse_rules("program:notepad.exe; title:secret; invalid; program:; title:  ");
        assert_eq!(rules.len(), 2);
        assert_eq!(rules[0], ExclusionRule::Program("notepad.exe".into()));
        assert_eq!(rules[1], ExclusionRule::Title("secret".into()));
    }

    #[test]
    fn matches_program_and_title_case_insensitively() {
        let rules = parse_rules("PROGRAM:Notepad.EXE;title:secret");
        assert!(is_excluded(&win("notepad.exe", "Untitled"), &rules));
        assert!(is_excluded(&win("calc.exe", "My Secret doc"), &rules));
        assert!(!is_excluded(&win("calc.exe", "Untitled"), &rules));
    }
}
