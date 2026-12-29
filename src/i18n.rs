use crate::model::{Screen, WindowState};
use crate::settings::LanguageMode;

pub(crate) mod errors;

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

pub fn state_name(language: Language, state: WindowState) -> &'static str {
    tr(
        language,
        match state {
            WindowState::Normal => "state_normal",
            WindowState::Minimized => "state_minimized",
            WindowState::Maximized => "state_maximized",
        },
    )
}

pub fn screen_name(language: Language, index: usize) -> String {
    tr(language, "a11y_screen_group").replace("{index}", &(index + 1).to_string())
}

pub fn screen_label(language: Language, index: usize, screen: &Screen) -> String {
    let (width, height) = screen.resolution();
    let mut label = format!(
        "{} · {width}x{height} · {}%",
        screen_name(language, index),
        screen.scale_percent()
    );
    if screen.primary {
        label.push_str(" · ");
        label.push_str(tr(language, "primary"));
    }
    label
}

pub fn tr(language: Language, key: &str) -> &'static str {
    match language {
        Language::ZhCn => match key {
            "center" => "居中到当前屏幕",
            "activate" => "激活到前台",
            "maximize" => "最大化",
            "minimize" => "最小化",
            "restore" => "还原",
            "topmost" => "置顶/取消置顶",
            "close" => "关闭",
            "pinned" => "置顶",
            "primary" => "主屏",
            "direction_auto" => "自动",
            "direction_portrait" => "竖向",
            "toggle_hint" => "如 ctrl+alt+space 或 off",
            "foreground_hint" => "如 ctrl+alt+m 或 off",
            "theme_saved" => "主题设置已保存",
            "preferences_saved" => "视图偏好已保存",
            "save_failed" => "保存设置失败：{error}",
            "exclude_saved" => "已保存 {count} 条排除规则",
            "exclude_cleared" => "已清空排除规则",
            "reset_done" => "已恢复默认设置",
            "reset_failed" => "恢复默认失败，请检查快捷键占用和设置权限：{error}",
            "screens_changed" => "屏幕配置已变化，已刷新",
            "enumeration_failed" => "枚举失败：{error}",
            "moved_screen" => "已移动到屏幕 {screen}",
            "moved_refresh" => "窗口已移动，请刷新屏幕列表",
            "recall_failed" => "唤出失败：{error}",
            "foreground_moved" => "已将前台窗口移到屏幕 {screen}",
            "invalid_tag" => "版本标签无效：{tag}",
            "windows_error" => "Windows 错误 {code}",
            "empty_windows" => "当前没有可管理的窗口",
            "empty_results" => "找不到匹配的窗口，请修改搜索条件",
            "settings" => "设置",
            "refresh" => "刷新",
            "undo" => "撤销上次移动 (Ctrl+Z)",
            "search" => "检索窗口 (Ctrl+F)",
            "always_on_top" => "本工具置顶",
            "settings_center" => "设置中心",
            "back" => "返回",
            "toggle_hotkey" => "唤出/隐藏全局快捷键",
            "hotkey_invalid" => "格式无效，示例 ctrl+alt+j 或 off",
            "hotkey_save_failed" => "{name} {key} 注册或保存失败，当前 {active} ({error})",
            "hotkey_unavailable" => "快捷键被占用或不可用，请在设置中更改或重试",
            "foreground_hotkey" => "前台窗口移屏全局快捷键",
            "save_hotkey" => "保存快捷键",
            "save_foreground_hotkey" => "保存前台移屏快捷键",
            "view_prefs" => "视图偏好",
            "exclusion_rules" => "排除规则（program:xxx; title:xxx）",
            "save_exclusion_rules" => "保存排除规则",
            "clear_exclusion_rules" => "清空排除规则",
            "privacy_title" => "预览隐私",
            "privacy_normal" => "正常（显示内容）",
            "privacy_glass" => "毛玻璃（抓取后模糊）",
            "privacy_hidden" => "完全隐藏（停止抓取）",
            "privacy_hint" => "毛玻璃保留色块和大致轮廓。所有模式下，标题、程序名和应用图标仍可见。",
            "privacy_saved" => "预览隐私设置已保存",
            "privacy_error" => "预览隐私仅本次生效，保存失败：{error}",
            "thumb_large" => "大缩略图",
            "thumb_small" => "小缩略图",
            "thumb_compact" => "紧凑图标",
            "restore_defaults" => "恢复默认设置",
            "language" => "语言",
            "theme" => "主题",
            "system_default" => "跟随系统",
            "light_theme" => "浅色",
            "dark_theme" => "深色",
            "language_saved" => "语言设置已保存",
            "autostart_on" => "开机自启：已开启",
            "autostart_off" => "开机自启：已关闭",
            "autostart_enabled" => "开机自启已开启",
            "autostart_disabled" => "开机自启已关闭",
            "autostart_failed" => "开机自启设置失败: {error}",
            "autostart_save_failed" => "开机自启偏好保存失败: {error}",
            "check_update" => "检查更新",
            "current_version" => "当前版本 v{version}",
            "update_checking" => "正在检查更新...",
            "update_available" => "发现新版本 v{latest}（当前 v{current}），请到 GitHub Releases 下载并核对 SHA256SUMS",
            "update_uptodate" => "已是最新版本 v{version}",
            "update_no_release" => "尚未发布正式版本",
            "update_failed" => "检查更新失败：{error}（未弹窗，可稍后重试）",
            "tray_open" => "唤出管理器",
            "tray_exit" => "退出 Window Move",
            "screen_status" => "{} 屏幕 · {} 窗口",
            "window_actions" => "窗口操作",
            "a11y_manager" => "Window Move 管理器",
            "a11y_view_switch" => "视图切换",
            "a11y_view_list" => "列表视图",
            "a11y_view_layout" => "布局视图",
            "a11y_search_value" => "搜索：{query}",
            "a11y_screen_group" => "屏幕 {index}",
            "a11y_separator" => "，",
            "a11y_toolbar" => "工具栏",
            "a11y_side_panel" => "操作面板",
            "a11y_window_list" => "窗口列表",
            "a11y_open_menu" => "打开的菜单",
            "state_normal" => "正常",
            "state_minimized" => "最小化",
            "state_maximized" => "最大化",
            "no_selection" => "未选中窗口",
            "select_hint" => "点击列表或布局中的窗口卡片",
            "offscreen" => "找回屏外窗口",
            "offscreen_title" => "屏外窗口",
            "offscreen_empty" => "当前没有屏外普通窗口",
            "move_to_screen" => "移动到屏幕",
            "cursor_screen" => "（鼠标所在屏幕）",
            "move_to_cursor" => "移到鼠标所在屏幕 (Ctrl+Shift+M)",
            "activated" => "窗口已激活",
            "activation_failed" => "无法激活窗口",
            "action_success" => "操作成功",
            "action_failed" => "操作失败: {error}",
            "move_failed" => "移动失败: {error}",
            "moved_to" => "已移动到 ({x}, {y})",
            "undo_done" => "已撤销上次移动",
            "undo_failed" => "撤销失败: {error}",
            "target_stale" => "目标窗口已失效，请重新选择",
            "layout_templates" => "布局模板",
            "quick_arrange" => "快速排列",
            "template_screen" => "目标窗口所在屏幕 {screen}",
            "template_applied" => "已应用{template}（可撤销）",
            "template_failed" => "模板失败: {error}",
            "template_left_half" => "左半屏",
            "template_right_half" => "右半屏",
            "template_quadrant_top_left" => "左上四分之一",
            "template_quadrant_top_right" => "右上四分之一",
            "template_quadrant_bottom_left" => "左下四分之一",
            "template_quadrant_bottom_right" => "右下四分之一",
            "template_center" => "居中",
            "template_cascade" => "层叠",
            "template_stack" => "堆叠",
            "template_tile" => "并排",
            "batch_preview_ready" => "已生成批量预览，确认后才会移动窗口",
            "batch_title" => "批量操作",
            "batch_selected_count" => "已选择 {count} 个窗口（Ctrl+点击可增减）",
            "batch_preview_move" => "批量移屏到屏幕",
            "batch_preview_template" => "批量套用{template}",
            "batch_preview_restore" => "恢复已保存布局",
            "batch_preview_screen" => "屏幕 {screen}",
            "batch_preview_hint" => "确认前不会移动任何窗口；执行后可整体撤销。",
            "layout_restore_missing_item" => "未找到匹配窗口",
            "layout_restore_ambiguous_item" => "多个候选，请选择",
            "batch_confirm" => "确认执行",
            "batch_cancel" => "取消",
            "batch_move_done" => "已批量移动 {count} 个窗口（可撤销）",
            "batch_template_done" => "已为 {count} 个窗口套用模板（可撤销）",
            "layout_restore_done" => "已恢复 {count} 个窗口布局（可撤销）",
            "batch_cancelled" => "已取消，未移动任何窗口: {error}",
            "batch_failed_item" => "{title}: {reason}（{error}），其后 {skipped} 个窗口未执行",
            "batch_item_invalid" => "窗口已失效",
            "batch_item_failed" => "移动失败",
            "batch_need_more" => "批量操作至少需要选择两个普通窗口",
            "batch_too_many" => "批量操作最多支持 {max} 个窗口",
            "batch_screen_invalid" => "目标屏幕已断开或发生变化，已取消",
            "batch_window_unusable" => "有 {count} 个窗口已失效或不是普通状态，已取消",
            "batch_save_layout" => "保存当前布局",
            "batch_restore_layout" => "恢复已保存布局",
            "drag_current_screen" => "当前屏幕",
            "drag_selected_count" => "已选 {count} 个窗口",
            "drag_drop_hint" => "拖到目标屏幕松开，按屏幕居中放置",
            "layout_saved_preview" => "已保存 {count} 个窗口的布局（仅本次运行有效）",
            "layout_save_empty" => "没有可保存的普通窗口",
            "layout_restore_missing" => "尚未保存布局",
            "layout_restore_unmatched" => "没有可匹配的窗口，未恢复",
            "layout_restore_ambiguous" => "存在多个同名窗口，请选择要恢复的窗口",
            _ => tr(Language::En, key),
        },
        Language::ZhTw => match key {
            "center" => "置中到目前螢幕",
            "activate" => "切換到前景",
            "maximize" => "最大化",
            "minimize" => "最小化",
            "restore" => "還原",
            "topmost" => "置頂/取消置頂",
            "close" => "關閉",
            "pinned" => "置頂",
            "primary" => "主螢幕",
            "direction_auto" => "自動",
            "direction_portrait" => "垂直",
            "toggle_hint" => "如 ctrl+alt+space 或 off",
            "foreground_hint" => "如 ctrl+alt+m 或 off",
            "theme_saved" => "主題設定已儲存",
            "preferences_saved" => "檢視偏好已儲存",
            "save_failed" => "無法儲存設定：{error}",
            "exclude_saved" => "已儲存 {count} 條排除規則",
            "exclude_cleared" => "已清除排除規則",
            "reset_done" => "已還原預設設定",
            "reset_failed" => "還原預設值失敗，請檢查快速鍵與設定權限：{error}",
            "screens_changed" => "螢幕配置已變更，已重新整理",
            "enumeration_failed" => "無法列舉視窗：{error}",
            "moved_screen" => "已移至螢幕 {screen}",
            "moved_refresh" => "視窗已移動，請重新整理螢幕清單",
            "recall_failed" => "無法叫出管理器：{error}",
            "foreground_moved" => "已將前景視窗移至螢幕 {screen}",
            "invalid_tag" => "版本標籤無效：{tag}",
            "windows_error" => "Windows 錯誤 {code}",
            "empty_windows" => "目前沒有可管理的視窗",
            "empty_results" => "找不到符合的視窗，請修改搜尋條件",
            "settings" => "設定",
            "refresh" => "重新整理",
            "undo" => "復原上次移動 (Ctrl+Z)",
            "search" => "搜尋視窗 (Ctrl+F)",
            "always_on_top" => "本工具置頂",
            "settings_center" => "設定中心",
            "back" => "返回",
            "toggle_hotkey" => "喚出/隱藏全域快速鍵",
            "hotkey_invalid" => "格式無效，範例 ctrl+alt+j 或 off",
            "hotkey_save_failed" => "{name} {key} 註冊或儲存失敗，目前 {active} ({error})",
            "hotkey_unavailable" => "快速鍵已被占用或無法使用，請在設定中變更或重試",
            "foreground_hotkey" => "前景視窗移屏全域快速鍵",
            "save_hotkey" => "儲存快速鍵",
            "save_foreground_hotkey" => "儲存前景移屏快速鍵",
            "view_prefs" => "檢視偏好",
            "exclusion_rules" => "排除規則（program:xxx; title:xxx）",
            "save_exclusion_rules" => "儲存排除規則",
            "clear_exclusion_rules" => "清空排除規則",
            "privacy_title" => "預覽隱私",
            "privacy_normal" => "正常（顯示內容）",
            "privacy_glass" => "毛玻璃（擷取後模糊）",
            "privacy_hidden" => "完全隱藏（停止擷取）",
            "privacy_hint" => "毛玻璃保留色塊和大致輪廓。所有模式下，標題、程式名稱和應用程式圖示仍可見。",
            "privacy_saved" => "已儲存預覽隱私設定",
            "privacy_error" => "預覽隱私僅本次生效，儲存失敗：{error}",
            "thumb_large" => "大縮圖",
            "thumb_small" => "小縮圖",
            "thumb_compact" => "精簡圖示",
            "restore_defaults" => "還原預設設定",
            "language" => "語言",
            "theme" => "主題",
            "system_default" => "跟隨系統",
            "light_theme" => "淺色",
            "dark_theme" => "深色",
            "language_saved" => "語言設定已儲存",
            "autostart_on" => "開機自動啟動：已開啟",
            "autostart_off" => "開機自動啟動：已關閉",
            "autostart_enabled" => "開機自動啟動已開啟",
            "autostart_disabled" => "開機自動啟動已關閉",
            "autostart_failed" => "開機自動啟動設定失敗: {error}",
            "autostart_save_failed" => "開機自動啟動偏好儲存失敗: {error}",
            "check_update" => "檢查更新",
            "current_version" => "目前版本 v{version}",
            "update_checking" => "正在檢查更新...",
            "update_available" => "發現新版本 v{latest}（目前 v{current}），請到 GitHub Releases 下載並核對 SHA256SUMS",
            "update_uptodate" => "已是最新版本 v{version}",
            "update_no_release" => "尚未發布正式版本",
            "update_failed" => "檢查更新失敗：{error}（未彈出視窗，可稍後重試）",
            "tray_open" => "喚出管理器",
            "tray_exit" => "結束 Window Move",
            "screen_status" => "{} 螢幕 · {} 視窗",
            "window_actions" => "視窗操作",
            "a11y_manager" => "Window Move 管理器",
            "a11y_view_switch" => "檢視切換",
            "a11y_view_list" => "列表檢視",
            "a11y_view_layout" => "佈局檢視",
            "a11y_search_value" => "搜尋：{query}",
            "a11y_screen_group" => "螢幕 {index}",
            "a11y_separator" => "，",
            "a11y_toolbar" => "工具列",
            "a11y_side_panel" => "操作面板",
            "a11y_window_list" => "視窗列表",
            "a11y_open_menu" => "開啟的選單",
            "state_normal" => "正常",
            "state_minimized" => "最小化",
            "state_maximized" => "最大化",
            "no_selection" => "未選取視窗",
            "select_hint" => "按一下清單或版面中的視窗卡片",
            "offscreen" => "找回螢幕外視窗",
            "offscreen_title" => "螢幕外視窗",
            "offscreen_empty" => "目前沒有螢幕外一般視窗",
            "move_to_screen" => "移動到螢幕",
            "cursor_screen" => "（滑鼠所在螢幕）",
            "move_to_cursor" => "移到滑鼠所在螢幕 (Ctrl+Shift+M)",
            "activated" => "視窗已啟用",
            "activation_failed" => "無法啟用視窗",
            "action_success" => "操作成功",
            "action_failed" => "操作失敗: {error}",
            "move_failed" => "移動失敗: {error}",
            "moved_to" => "已移動到 ({x}, {y})",
            "undo_done" => "已復原上次移動",
            "undo_failed" => "復原失敗: {error}",
            "target_stale" => "目標視窗已失效，請重新選取",
            "layout_templates" => "版面範本",
            "quick_arrange" => "快速排列",
            "template_screen" => "目標視窗所在螢幕 {screen}",
            "template_applied" => "已套用{template}（可復原）",
            "template_failed" => "範本失敗: {error}",
            "template_left_half" => "左半螢幕",
            "template_right_half" => "右半螢幕",
            "template_quadrant_top_left" => "左上四分之一",
            "template_quadrant_top_right" => "右上四分之一",
            "template_quadrant_bottom_left" => "左下四分之一",
            "template_quadrant_bottom_right" => "右下四分之一",
            "template_center" => "置中",
            "template_cascade" => "層疊",
            "template_stack" => "堆疊",
            "template_tile" => "並排",
            "batch_preview_ready" => "已產生批次預覽，確認後才會移動視窗",
            "batch_title" => "批次操作",
            "batch_selected_count" => "已選取 {count} 個視窗（Ctrl+點擊可增減）",
            "batch_preview_move" => "批次移屏到螢幕",
            "batch_preview_template" => "批次套用{template}",
            "batch_preview_restore" => "復原已儲存版面",
            "batch_preview_screen" => "螢幕 {screen}",
            "batch_preview_hint" => "確認前不會移動任何視窗；執行後可整體復原。",
            "layout_restore_missing_item" => "找不到符合的視窗",
            "layout_restore_ambiguous_item" => "多個候選，請選擇",
            "batch_confirm" => "確認執行",
            "batch_cancel" => "取消",
            "batch_move_done" => "已批次移動 {count} 個視窗（可復原）",
            "batch_template_done" => "已為 {count} 個視窗套用範本（可復原）",
            "layout_restore_done" => "已復原 {count} 個視窗版面（可復原）",
            "batch_cancelled" => "已取消，未移動任何視窗: {error}",
            "batch_failed_item" => "{title}: {reason}（{error}），其後 {skipped} 個視窗未執行",
            "batch_item_invalid" => "視窗已失效",
            "batch_item_failed" => "移動失敗",
            "batch_need_more" => "批次操作至少需要選取兩個一般視窗",
            "batch_too_many" => "批次操作最多支援 {max} 個視窗",
            "batch_screen_invalid" => "目標螢幕已斷開或發生變化，已取消",
            "batch_window_unusable" => "有 {count} 個視窗已失效或不是一般狀態，已取消",
            "batch_save_layout" => "儲存目前版面",
            "batch_restore_layout" => "復原已儲存版面",
            "drag_current_screen" => "目前螢幕",
            "drag_selected_count" => "已選取 {count} 個視窗",
            "drag_drop_hint" => "拖到目標螢幕放開，依螢幕置中放置",
            "layout_saved_preview" => "已儲存 {count} 個視窗的版面（僅本次執行有效）",
            "layout_save_empty" => "沒有可儲存的一般視窗",
            "layout_restore_missing" => "尚未儲存版面",
            "layout_restore_unmatched" => "沒有可符合的視窗，未復原",
            "layout_restore_ambiguous" => "存在多個同名視窗，請選擇要復原的視窗",
            _ => tr(Language::En, key),
        },
        Language::En => match key {
            "center" => "Center on this screen",
            "activate" => "Bring to front",
            "maximize" => "Maximize",
            "minimize" => "Minimize",
            "restore" => "Restore",
            "topmost" => "Toggle always on top",
            "close" => "Close",
            "pinned" => "Always on top",
            "primary" => "Primary",
            "direction_auto" => "Auto",
            "direction_portrait" => "Vertical",
            "toggle_hint" => "ctrl+alt+space or off",
            "foreground_hint" => "ctrl+alt+m or off",
            "theme_saved" => "Theme saved",
            "preferences_saved" => "View preferences saved",
            "save_failed" => "Could not save settings: {error}",
            "exclude_saved" => "Exclusion rules saved: {count}",
            "exclude_cleared" => "Exclusion rules cleared",
            "reset_done" => "Defaults restored",
            "reset_failed" => "Could not restore defaults. Check hotkeys and settings permissions: {error}",
            "screens_changed" => "Display changes detected. List refreshed.",
            "enumeration_failed" => "Could not list windows: {error}",
            "moved_screen" => "Moved to screen {screen}",
            "moved_refresh" => "Window moved. Refresh the screen list.",
            "recall_failed" => "Could not show the manager: {error}",
            "foreground_moved" => "Moved the foreground window to screen {screen}",
            "invalid_tag" => "Invalid version tag: {tag}",
            "windows_error" => "Windows error {code}",
            "empty_windows" => "No windows to manage",
            "empty_results" => "No matching windows. Try another search.",
            "settings" => "Settings",
            "refresh" => "Refresh",
            "undo" => "Undo last move (Ctrl+Z)",
            "search" => "Search (Ctrl+F)",
            "always_on_top" => "Keep tool on top",
            "settings_center" => "Settings Center",
            "back" => "Back",
            "toggle_hotkey" => "Toggle manager global hotkey",
            "hotkey_invalid" => "Invalid shortcut. Try ctrl+alt+j or off",
            "hotkey_save_failed" => "Cannot register or save {name} {key}. Active binding: {active} ({error})",
            "hotkey_unavailable" => "Hotkey busy or unavailable. Change it or retry in Settings",
            "foreground_hotkey" => "Move foreground window global hotkey",
            "save_hotkey" => "Save hotkey",
            "save_foreground_hotkey" => "Save foreground hotkey",
            "view_prefs" => "View preferences",
            "exclusion_rules" => "Exclusion rules (program:xxx; title:xxx)",
            "save_exclusion_rules" => "Save exclusion rules",
            "clear_exclusion_rules" => "Clear exclusion rules",
            "privacy_title" => "Preview privacy",
            "privacy_normal" => "Normal (show content)",
            "privacy_glass" => "Frosted (capture & blur)",
            "privacy_hidden" => "Hidden (stop capture)",
            "privacy_hint" => "Frosted previews show colors and broad shapes. Titles, app names and icons stay visible in all modes.",
            "privacy_saved" => "Preview privacy saved",
            "privacy_error" => "Preview privacy applies to this session only. Could not save settings. {error}",
            "thumb_large" => "Large",
            "thumb_small" => "Small",
            "thumb_compact" => "App icons",
            "restore_defaults" => "Restore defaults",
            "language" => "Language",
            "theme" => "Theme",
            "system_default" => "System",
            "light_theme" => "Light",
            "dark_theme" => "Dark",
            "language_saved" => "Language preference saved",
            "autostart_on" => "Start with Windows: On",
            "autostart_off" => "Start with Windows: Off",
            "autostart_enabled" => "Start with Windows is on",
            "autostart_disabled" => "Start with Windows is off",
            "autostart_failed" => "Start with Windows setting failed: {error}",
            "autostart_save_failed" => "Start with Windows preference save failed: {error}",
            "check_update" => "Check for updates",
            "current_version" => "Current version v{version}",
            "update_checking" => "Checking for updates...",
            "update_available" => "New version v{latest} is available (current v{current}); download it from GitHub Releases and verify SHA256SUMS",
            "update_uptodate" => "You are on the latest version (v{version})",
            "update_no_release" => "No release has been published yet",
            "update_failed" => "Update check failed: {error} (no popup; try again later)",
            "tray_open" => "Open manager",
            "tray_exit" => "Exit Window Move",
            "screen_status" => "Screens: {} · Windows: {}",
            "window_actions" => "Window actions",
            "a11y_manager" => "Window Move manager",
            "a11y_view_switch" => "View switch",
            "a11y_view_list" => "List view",
            "a11y_view_layout" => "Layout view",
            "a11y_search_value" => "Search: {query}",
            "a11y_screen_group" => "Screen {index}",
            "a11y_separator" => ", ",
            "a11y_toolbar" => "Toolbar",
            "a11y_side_panel" => "Action panel",
            "a11y_window_list" => "Window list",
            "a11y_open_menu" => "Open menu",
            "state_normal" => "Normal",
            "state_minimized" => "Minimized",
            "state_maximized" => "Maximized",
            "no_selection" => "No window selected",
            "select_hint" => "Click a window card in list or layout view",
            "offscreen" => "Recover off-screen",
            "offscreen_title" => "Off-screen windows",
            "offscreen_empty" => "No off-screen normal windows",
            "move_to_screen" => "Move to screen",
            "cursor_screen" => " (pointer screen)",
            "move_to_cursor" => "Move to pointer screen (Ctrl+Shift+M)",
            "activated" => "Window activated",
            "activation_failed" => "Could not activate window",
            "action_success" => "Action succeeded",
            "action_failed" => "Action failed: {error}",
            "move_failed" => "Move failed: {error}",
            "moved_to" => "Moved to ({x}, {y})",
            "undo_done" => "Undid last move",
            "undo_failed" => "Undo failed: {error}",
            "target_stale" => "Target window is gone; please reselect",
            "layout_templates" => "Layout templates",
            "quick_arrange" => "Quick arrange",
            "template_screen" => "Window on screen {screen}",
            "template_applied" => "Applied {template} (undoable)",
            "template_failed" => "Template failed: {error}",
            "template_left_half" => "Left half",
            "template_right_half" => "Right half",
            "template_quadrant_top_left" => "Top-left quarter",
            "template_quadrant_top_right" => "Top-right quarter",
            "template_quadrant_bottom_left" => "Bottom-left quarter",
            "template_quadrant_bottom_right" => "Bottom-right quarter",
            "template_center" => "Center",
            "template_cascade" => "Cascade",
            "template_stack" => "Stack",
            "template_tile" => "Tile",
            "batch_preview_ready" => "Batch preview ready; windows move only after you confirm",
            "batch_title" => "Batch actions",
            "batch_selected_count" => "{count} windows selected (Ctrl+click to add or remove)",
            "batch_preview_move" => "Move the batch to screen",
            "batch_preview_template" => "Apply {template} to the batch",
            "batch_preview_restore" => "Restore saved layout",
            "batch_preview_screen" => "Screen {screen}",
            "batch_preview_hint" => {
                "Nothing moves before you confirm; the whole batch can be undone afterwards."
            }
            "layout_restore_missing_item" => "no matching window",
            "layout_restore_ambiguous_item" => "several candidates, choose one",
            "batch_confirm" => "Confirm",
            "batch_cancel" => "Cancel",
            "batch_move_done" => "Moved {count} windows (undoable)",
            "batch_template_done" => "Applied the template to {count} windows (undoable)",
            "layout_restore_done" => "Restored the layout of {count} windows (undoable)",
            "batch_cancelled" => "Cancelled without moving any window: {error}",
            "batch_failed_item" => {
                "{title}: {reason} ({error}); {skipped} later windows were left untouched"
            }
            "batch_item_invalid" => "window is gone",
            "batch_item_failed" => "move failed",
            "batch_need_more" => "Select at least two normal windows for a batch",
            "batch_too_many" => "A batch supports at most {max} windows",
            "batch_screen_invalid" => "The target screen was disconnected or changed; cancelled",
            "batch_window_unusable" => "{count} windows are gone or not normal; cancelled",
            "batch_save_layout" => "Save current layout",
            "batch_restore_layout" => "Restore saved layout",
            "drag_current_screen" => "Current screen",
            "drag_selected_count" => "{count} windows selected",
            "drag_drop_hint" => "Drop on a target screen to center it there",
            "layout_saved_preview" => "Saved the layout of {count} windows (this session only)",
            "layout_save_empty" => "There are no normal windows to save",
            "layout_restore_missing" => "No layout has been saved yet",
            "layout_restore_unmatched" => "No windows matched; nothing was restored",
            "layout_restore_ambiguous" => {
                "Several windows share a title; choose which one to restore"
            }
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

    #[test]
    fn all_template_keys_have_three_translations() {
        for template in crate::templates::LayoutTemplate::ALL {
            let key = template.label_key();
            let zh_cn = tr(Language::ZhCn, key);
            let zh_tw = tr(Language::ZhTw, key);
            let en = tr(Language::En, key);
            assert!(!zh_cn.is_empty());
            assert!(!zh_tw.is_empty());
            assert!(!en.is_empty());
            assert_ne!(zh_cn, en, "missing zh-CN for {key}");
            assert_ne!(zh_tw, en, "missing zh-TW for {key}");
        }
        for key in [
            "layout_templates",
            "quick_arrange",
            "template_screen",
            "template_applied",
            "template_failed",
        ] {
            assert!(!tr(Language::ZhCn, key).is_empty());
            assert!(!tr(Language::ZhTw, key).is_empty());
            assert!(!tr(Language::En, key).is_empty());
            assert_ne!(tr(Language::ZhCn, key), tr(Language::En, key));
            assert_ne!(tr(Language::ZhTw, key), tr(Language::En, key));
        }
    }

    #[test]
    fn tray_autostart_and_update_keys_have_three_translations() {
        for key in [
            "autostart_on",
            "autostart_off",
            "autostart_enabled",
            "autostart_disabled",
            "autostart_failed",
            "autostart_save_failed",
            "check_update",
            "current_version",
            "update_checking",
            "update_available",
            "update_uptodate",
            "update_no_release",
            "update_failed",
            "tray_open",
            "tray_exit",
        ] {
            let zh_cn = tr(Language::ZhCn, key);
            let zh_tw = tr(Language::ZhTw, key);
            let en = tr(Language::En, key);
            assert!(!zh_cn.is_empty(), "missing zh-CN for {key}");
            assert!(!zh_tw.is_empty(), "missing zh-TW for {key}");
            assert!(!en.is_empty(), "missing En for {key}");
            assert_ne!(zh_cn, en, "zh-CN falls back for {key}");
            assert_ne!(zh_tw, en, "zh-TW falls back for {key}");
        }
    }
}
