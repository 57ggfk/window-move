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
        let kind = kind.trim().to_ascii_lowercase();
        // Only decode explicitly escaped rules. Legacy rules may contain literal %3B.
        let decode = |field: &str| {
            if kind.ends_with("-escaped") {
                field
                    .replace("%3B", ";")
                    .replace("%0A", "\n")
                    .replace("%0D", "\r")
                    .replace("%20", " ")
                    .replace("%25", "%")
                    .to_ascii_lowercase()
            } else {
                field.trim().to_ascii_lowercase()
            }
        };
        match kind.as_str() {
            "program" | "program-escaped" => {
                let value = decode(value);
                (!value.is_empty()).then_some(Self::Program(value))
            }
            "title" | "title-escaped" => {
                let value = decode(value);
                (!value.is_empty()).then_some(Self::Title(value))
            }
            "window" | "window-escaped" => {
                let (program, title) = value.split_once('|')?;
                let program = decode(program);
                let title = decode(title);
                (!program.is_empty() && !title.is_empty())
                    .then_some(Self::Window { program, title })
            }
            _ => None,
        }
    }

    pub fn storage(&self) -> String {
        let needs_escape = |text: &str| text.contains([';', '\n', '\r']) || text.trim() != text;
        let (kind, value, escape) = match self {
            Self::Program(value) => ("program", value.clone(), needs_escape(value)),
            Self::Title(value) => ("title", value.clone(), needs_escape(value)),
            Self::Window { program, title } => (
                "window",
                format!("{program}|{title}"),
                needs_escape(program) || needs_escape(title),
            ),
        };
        if escape {
            let escaped = value
                .replace('%', "%25")
                .replace(';', "%3B")
                .replace('\n', "%0A")
                .replace('\r', "%0D")
                .replace(' ', "%20");
            format!("{kind}-escaped:{escaped}")
        } else {
            format!("{kind}:{value}")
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
    fn exact_rules_survive_delimiters_and_keep_their_scope() {
        let item = win("Editor.exe", "Project A;title:other | X%20");
        let rule = rule_for_window(&item);
        let decoded = parse_rules(&rule.storage());
        assert_eq!(decoded, [rule]);
        assert!(is_ignored(&item, &decoded));
        assert!(!is_ignored(&win("other.exe", "other"), &decoded));
        assert!(!is_ignored(&win("Editor.exe", "Project A"), &decoded));
        let program = rule_for_app(&win("Office;title:other.exe", "A"));
        assert_eq!(parse_rules(&program.storage()), [program]);
        assert!(is_ignored(
            &win("Editor.exe", "literal%3B"),
            &parse_rules("window:Editor.exe|literal%3B")
        ));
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
