use iced::futures::channel::mpsc::{self, Sender};
use iced::futures::StreamExt;
use std::cmp::Ordering;
use std::io;
use std::sync::Mutex;

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const RELEASES_URL: &str = "https://api.github.com/repos/57ggfk/window-move/releases/latest";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UpdateOutcome {
    Available { latest: String, current: String },
    UpToDate { version: String },
    NoRelease,
    InvalidTag(String),
    WindowsError(i32),
    Failed(String),
}

pub fn strip_version_prefix(version: &str) -> &str {
    version
        .strip_prefix('v')
        .or_else(|| version.strip_prefix('V'))
        .unwrap_or(version)
}

pub fn compare_versions(left: &str, right: &str) -> Option<Ordering> {
    let parse = |version: &str| -> Option<Vec<u32>> {
        strip_version_prefix(version)
            .split('.')
            .map(|segment| segment.parse::<u32>().ok())
            .collect()
    };
    let (Some(left), Some(right)) = (parse(left), parse(right)) else {
        return None;
    };
    for (left_segment, right_segment) in left.iter().zip(right.iter()) {
        match left_segment.cmp(right_segment) {
            Ordering::Equal => continue,
            other => return Some(other),
        }
    }
    Some(left.len().cmp(&right.len()))
}

pub fn parse_tag_name(body: &str) -> Option<&str> {
    let tag_field = body.find("\"tag_name\"")?;
    let remainder = &body[tag_field + "\"tag_name\"".len()..];
    let value_start = remainder.find('"')? + 1;
    let value = &remainder[value_start..];
    let value_end = value.find('"')?;
    let tag = &value[..value_end];
    (!tag.is_empty()).then_some(tag)
}

pub fn evaluate(current: &str, fetched: io::Result<Option<String>>) -> UpdateOutcome {
    match fetched {
        Err(error) => error.raw_os_error().map_or_else(
            || UpdateOutcome::Failed(error.to_string()),
            UpdateOutcome::WindowsError,
        ),
        Ok(None) => UpdateOutcome::NoRelease,
        Ok(Some(tag)) => {
            let Some(ordering) = compare_versions(current, &tag) else {
                return UpdateOutcome::InvalidTag(tag);
            };
            if ordering == Ordering::Less {
                UpdateOutcome::Available {
                    latest: strip_version_prefix(&tag).to_string(),
                    current: strip_version_prefix(current).to_string(),
                }
            } else {
                UpdateOutcome::UpToDate {
                    version: strip_version_prefix(current).to_string(),
                }
            }
        }
    }
}

pub fn subscription() -> iced::Subscription<UpdateOutcome> {
    iced::Subscription::run(outcome_stream)
}

fn outcome_stream() -> impl iced::futures::Stream<Item = UpdateOutcome> {
    iced::futures::stream::unfold((), |()| async move {
        let (sender, mut receiver) = mpsc::channel(8);
        set_outcome_sender(sender);
        loop {
            match receiver.next().await {
                Some(outcome) => return Some((outcome, ())),
                None => return None,
            }
        }
    })
}

fn set_outcome_sender(sender: Sender<UpdateOutcome>) {
    if let Ok(mut guard) = OUTCOME_SENDER.lock() {
        *guard = Some(sender);
    }
}

#[cfg_attr(test, allow(dead_code))]
fn take_outcome_sender() -> Option<Sender<UpdateOutcome>> {
    OUTCOME_SENDER
        .lock()
        .ok()
        .and_then(|mut guard| guard.take())
}

static OUTCOME_SENDER: Mutex<Option<Sender<UpdateOutcome>>> = Mutex::new(None);

pub fn spawn_check() {
    #[cfg(not(test))]
    std::thread::spawn(|| {
        let fetched = crate::win32::fetch_latest_tag();
        if let Some(mut sender) = take_outcome_sender() {
            let _ = sender.try_send(evaluate(CURRENT_VERSION, fetched));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_comparison_ignores_v_prefix_and_uses_segments() {
        assert_eq!(compare_versions("0.1.0", "v0.1.1"), Some(Ordering::Less));
        assert_eq!(compare_versions("v0.2.0", "0.10.0"), Some(Ordering::Less));
        assert_eq!(compare_versions("0.1.1", "0.1.0"), Some(Ordering::Greater));
        assert_eq!(compare_versions("0.1.0", "0.1.0"), Some(Ordering::Equal));
        assert_eq!(compare_versions("0.1", "0.1.0"), Some(Ordering::Less));
        assert_eq!(compare_versions("1.0", "1.0.0"), Some(Ordering::Less));
    }

    #[test]
    fn version_comparison_rejects_invalid_versions() {
        assert_eq!(compare_versions("0.1.0", "latest"), None);
        assert_eq!(compare_versions("0.1.0", "0.1.x"), None);
        assert_eq!(compare_versions("", "0.1.0"), None);
        assert_eq!(compare_versions("0..1", "0.1.0"), None);
    }

    #[test]
    fn tag_name_parsing_reads_the_first_string_value() {
        let body = r#"{"url":"https://api.github.com","tag_name":"v0.1.1","draft":false}"#;
        assert_eq!(parse_tag_name(body), Some("v0.1.1"));
        assert_eq!(parse_tag_name(r#"{"tag_name":""}"#), None);
        assert_eq!(parse_tag_name(r#"{"message":"Not Found"}"#), None);
        assert_eq!(parse_tag_name(""), None);
    }

    #[test]
    fn evaluate_maps_fetch_results_to_outcomes() {
        assert_eq!(
            evaluate("0.1.0", Ok(Some("v0.1.1".into()))),
            UpdateOutcome::Available {
                latest: "0.1.1".into(),
                current: "0.1.0".into()
            }
        );
        assert_eq!(
            evaluate("0.1.0", Ok(Some("v0.1.0".into()))),
            UpdateOutcome::UpToDate {
                version: "0.1.0".into()
            }
        );
        assert_eq!(evaluate("0.1.0", Ok(None)), UpdateOutcome::NoRelease);
        let failed = evaluate("0.1.0", Err(io::Error::other("offline")));
        assert_eq!(failed, UpdateOutcome::Failed("offline".into()));
        let invalid = evaluate("0.1.0", Ok(Some("latest".into())));
        assert_eq!(invalid, UpdateOutcome::InvalidTag("latest".into()));
    }

    #[test]
    fn current_version_matches_the_package() {
        assert!(!CURRENT_VERSION.is_empty());
        assert_eq!(
            compare_versions(CURRENT_VERSION, CURRENT_VERSION),
            Some(Ordering::Equal)
        );
    }
}
