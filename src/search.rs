#![forbid(unsafe_code)]

use crate::model::WindowInfo;

/// Whether a window matches a keyword query (program/title/handle/screen).
pub fn window_matches_query(win: &WindowInfo, query: &str) -> bool {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return true;
    }
    let haystack = format!(
        "{} {} {:#x} screen {}", // handle hex + human screen
        win.program,
        win.title,
        win.hwnd,
        win.screen + 1
    )
    .to_lowercase();
    // Chinese screen label support.
    let haystack = format!("{haystack} 屏幕 {}", win.screen + 1);
    haystack.contains(&q)
}
