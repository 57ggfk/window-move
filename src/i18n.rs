use crate::settings::LanguageMode;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Language {
    ZhCn,
    ZhTw,
    #[default]
    En,
}

impl Language {
    pub fn resolve(mode: LanguageMode, system_lcid: u16) -> Self {
        match mode {
            LanguageMode::SimplifiedChinese => Self::ZhCn,
            LanguageMode::TraditionalChinese => Self::ZhTw,
            LanguageMode::English => Self::En,
            LanguageMode::System => match system_lcid {
                0x0004 | 0x0804 | 0x1004 => Self::ZhCn,
                0x0404 | 0x0C04 | 0x1404 | 0x7C04 => Self::ZhTw,
                _ => Self::En,
            },
        }
    }
}

pub fn tr(language: Language, key: &str) -> &'static str {
    match language {
        Language::ZhCn => match key {
            "settings" => "设置",
            "refresh" => "刷新",
            "undo" => "撤销上次移动 (Ctrl+Z)",
            "search" => "检索窗口...",
            "always_on_top" => "本工具置顶",
            "settings_center" => "设置中心",
            "back" => "返回",
            "toggle_hotkey" => "唤出/隐藏全局快捷键",
            "foreground_hotkey" => "前台窗口移屏全局快捷键",
            "save_hotkey" => "保存快捷键",
            "save_foreground_hotkey" => "保存前台移屏快捷键",
            "view_prefs" => "视图偏好",
            "exclusion_rules" => "排除规则（program:xxx; title:xxx）",
            "save_exclusion_rules" => "保存排除规则",
            "clear_exclusion_rules" => "清空排除规则",
            "privacy_mode_on" => "隐私模式：已开启（停止抓取）",
            "privacy_mode_off" => "隐私模式：已关闭（允许抓取）",
            "restore_defaults" => "恢复默认设置",
            "language" => "语言：跟随系统/简中/繁中/English",
            "theme" => "主题：跟随系统/浅色/深色",
            "language_saved" => "语言设置已保存",
            "screen_status" => "{} 屏幕 · {} 窗口",
            "window_actions" => "窗口操作",
            "no_selection" => "未选中窗口",
            "select_hint" => "点击列表或布局中的窗口卡片",
            "offscreen" => "找回屏外窗口",
            "offscreen_title" => "屏外窗口",
            "offscreen_empty" => "当前没有屏外普通窗口",
            "move_to_screen" => "移动到屏幕",
            "cursor_screen" => "（鼠标所在屏幕）",
            "move_to_cursor" => "移到鼠标所在屏幕 (Ctrl+Shift+M)",
            "action_success" => "操作成功",
            "action_failed" => "操作失败: {error}",
            "move_failed" => "移动失败: {error}",
            "moved_to" => "已移动到 ({x}, {y})",
            "undo_done" => "已撤销上次移动",
            "undo_failed" => "撤销失败: {error}",
            "target_stale" => "目标窗口已失效，请重新选择",
            _ => tr(Language::En, key),
        },
        Language::ZhTw => match key {
            "settings" => "設定",
            "refresh" => "重新整理",
            "undo" => "復原上次移動 (Ctrl+Z)",
            "search" => "搜尋視窗...",
            "always_on_top" => "本工具置頂",
            "settings_center" => "設定中心",
            "back" => "返回",
            "toggle_hotkey" => "喚出/隱藏全域快速鍵",
            "foreground_hotkey" => "前景視窗移屏全域快速鍵",
            "save_hotkey" => "儲存快速鍵",
            "save_foreground_hotkey" => "儲存前景移屏快速鍵",
            "view_prefs" => "檢視偏好",
            "exclusion_rules" => "排除規則（program:xxx; title:xxx）",
            "save_exclusion_rules" => "儲存排除規則",
            "clear_exclusion_rules" => "清空排除規則",
            "privacy_mode_on" => "隱私模式：已開啟（停止擷取）",
            "privacy_mode_off" => "隱私模式：已關閉（允許擷取）",
            "restore_defaults" => "還原預設設定",
            "language" => "語言：跟隨系統/簡中/繁中/English",
            "theme" => "主題：跟隨系統/淺色/深色",
            "language_saved" => "語言設定已儲存",
            "screen_status" => "{} 螢幕 · {} 視窗",
            "window_actions" => "視窗操作",
            "no_selection" => "未選取視窗",
            "select_hint" => "按一下清單或版面中的視窗卡片",
            "offscreen" => "找回螢幕外視窗",
            "offscreen_title" => "螢幕外視窗",
            "offscreen_empty" => "目前沒有螢幕外一般視窗",
            "move_to_screen" => "移動到螢幕",
            "cursor_screen" => "（滑鼠所在螢幕）",
            "move_to_cursor" => "移到滑鼠所在螢幕 (Ctrl+Shift+M)",
            "action_success" => "操作成功",
            "action_failed" => "操作失敗: {error}",
            "move_failed" => "移動失敗: {error}",
            "moved_to" => "已移動到 ({x}, {y})",
            "undo_done" => "已復原上次移動",
            "undo_failed" => "復原失敗: {error}",
            "target_stale" => "目標視窗已失效，請重新選取",
            _ => tr(Language::En, key),
        },
        Language::En => match key {
            "settings" => "Settings",
            "refresh" => "Refresh",
            "undo" => "Undo last move (Ctrl+Z)",
            "search" => "Search windows...",
            "always_on_top" => "Keep tool on top",
            "settings_center" => "Settings Center",
            "back" => "Back",
            "toggle_hotkey" => "Toggle manager global hotkey",
            "foreground_hotkey" => "Move foreground window global hotkey",
            "save_hotkey" => "Save hotkey",
            "save_foreground_hotkey" => "Save foreground hotkey",
            "view_prefs" => "View preferences",
            "exclusion_rules" => "Exclusion rules (program:xxx; title:xxx)",
            "save_exclusion_rules" => "Save exclusion rules",
            "clear_exclusion_rules" => "Clear exclusion rules",
            "privacy_mode_on" => "Privacy mode: On (capture stopped)",
            "privacy_mode_off" => "Privacy mode: Off (capture enabled)",
            "restore_defaults" => "Restore defaults",
            "language" => "Language: System / 简体中文 / 繁體中文 / English",
            "theme" => "Theme: System / Light / Dark",
            "language_saved" => "Language preference saved",
            "screen_status" => "{} screens · {} windows",
            "window_actions" => "Window actions",
            "no_selection" => "No window selected",
            "select_hint" => "Click a window card in list or layout view",
            "offscreen" => "Recover off-screen",
            "offscreen_title" => "Off-screen windows",
            "offscreen_empty" => "No off-screen normal windows",
            "move_to_screen" => "Move to screen",
            "cursor_screen" => " (pointer screen)",
            "move_to_cursor" => "Move to pointer screen (Ctrl+Shift+M)",
            "action_success" => "Action succeeded",
            "action_failed" => "Action failed: {error}",
            "move_failed" => "Move failed: {error}",
            "moved_to" => "Moved to ({x}, {y})",
            "undo_done" => "Undid last move",
            "undo_failed" => "Undo failed: {error}",
            "target_stale" => "Target window is gone; please reselect",
            _ => "",
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_system_languages_with_english_fallback() {
        assert_eq!(
            Language::resolve(LanguageMode::System, 0x0804),
            Language::ZhCn
        );
        assert_eq!(
            Language::resolve(LanguageMode::System, 0x0404),
            Language::ZhTw
        );
        assert_eq!(
            Language::resolve(LanguageMode::System, 0x0409),
            Language::En
        );
        assert_eq!(
            Language::resolve(LanguageMode::System, 0x0411),
            Language::En
        );
        assert_eq!(
            Language::resolve(LanguageMode::SimplifiedChinese, 0x0411),
            Language::ZhCn
        );
        assert_eq!(
            Language::resolve(LanguageMode::TraditionalChinese, 0x0411),
            Language::ZhTw
        );
    }

    #[test]
    fn missing_translation_falls_back_to_english() {
        assert_eq!(
            tr(Language::ZhCn, "unknown_key"),
            tr(Language::En, "unknown_key")
        );
        assert_eq!(
            tr(Language::ZhTw, "unknown_key"),
            tr(Language::En, "unknown_key")
        );
        assert_ne!(tr(Language::ZhCn, "settings"), tr(Language::En, "settings"));
        assert_ne!(tr(Language::ZhTw, "settings"), tr(Language::En, "settings"));
    }
}
