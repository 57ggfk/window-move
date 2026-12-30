use crate::model::WindowInfo;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum IgnoreRule {
    Program(String),
    Title(String),
    Window { program: String, title: String },
}

impl IgnoreRule {
    pub fn parse(raw: &str) -> Option<Self> {
        let (kind, value) = raw.trim().split_once(':')?;
        match kind.trim().to_ascii_lowercase().as_str() {
            "program" => {
                let value = value.trim().to_ascii_lowercase();
                (!value.is_empty()).then_some(Self::Program(value))
            }
            "title" => {
                let value = value.trim().to_ascii_lowercase();
                (!value.is_empty()).then_some(Self::Title(value))
            }
            "window" => {
                let (program, title) = value.trim().split_once('|')?;
                let program = program.trim().to_ascii_lowercase();
                let title = title.trim().to_ascii_lowercase();
                (!program.is_empty() && !title.is_empty())
                    .then_some(Self::Window { program, title })
            }
            _ => None,
        }
    }

    pub fn storage(&self) -> String {
        match self {
            Self::Program(value) => format!("program:{value}"),
            Self::Title(value) => format!("title:{value}"),
            Self::Window { program, title } => format!("window:{program}|{title}"),
        }
    }

    pub fn matches(&self, win: &WindowInfo) -> bool {
        match self {
            Self::Program(needle) => win.program.to_ascii_lowercase().contains(needle),
            Self::Title(needle) => win.title.to_ascii_lowercase().contains(needle),
            Self::Window { program, title } => {
                win.program.eq_ignore_ascii_case(program) && win.title.eq_ignore_ascii_case(title)
            }
        }
    }
}

pub fn parse_rules(raw: &str) -> Vec<IgnoreRule> {
    raw.split(';').filter_map(IgnoreRule::parse).collect()
}

pub fn serialize_rules(rules: &[IgnoreRule]) -> Vec<String> {
    rules.iter().map(IgnoreRule::storage).collect()
}

pub fn is_ignored(win: &WindowInfo, rules: &[IgnoreRule]) -> bool {
    rules.iter().any(|rule| rule.matches(win))
}

pub fn rule_for_window(win: &WindowInfo) -> IgnoreRule {
    IgnoreRule::Window {
        program: win.program.to_ascii_lowercase(),
        title: win.title.to_ascii_lowercase(),
    }
}

pub fn rule_for_app(win: &WindowInfo) -> IgnoreRule {
    IgnoreRule::Program(win.program.to_ascii_lowercase())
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
        let rules = parse_rules(
            "program:notepad.exe; title:secret; window:Editor.EXE|Draft; invalid; program:; title:  ; window:editor.exe|",
        );
        assert_eq!(rules.len(), 3);
        assert_eq!(rules[0], IgnoreRule::Program("notepad.exe".into()));
        assert_eq!(rules[1], IgnoreRule::Title("secret".into()));
        assert_eq!(
            rules[2],
            IgnoreRule::Window {
                program: "editor.exe".into(),
                title: "draft".into()
            }
        );
    }

    #[test]
    fn matches_program_and_title_case_insensitively() {
        let rules = parse_rules("PROGRAM:Notepad.EXE;title:secret");
        assert!(is_ignored(&win("notepad.exe", "Untitled"), &rules));
        assert!(is_ignored(&win("calc.exe", "My Secret doc"), &rules));
        assert!(!is_ignored(&win("calc.exe", "Untitled"), &rules));
    }

    #[test]
    fn window_rules_require_the_exact_program_and_title() {
        let rules = vec![IgnoreRule::Window {
            program: "editor.exe".into(),
            title: "draft".into(),
        }];
        assert!(is_ignored(&win("Editor.EXE", "Draft"), &rules));
        assert!(!is_ignored(&win("other.exe", "Draft"), &rules));
        assert!(!is_ignored(&win("editor.exe", "Draft two"), &rules));
        assert_eq!(
            rule_for_window(&win("Editor.EXE", "Draft")).storage(),
            "window:editor.exe|draft"
        );
        assert_eq!(
            rule_for_app(&win("Editor.EXE", "Draft")).storage(),
            "program:editor.exe"
        );
    }
}
