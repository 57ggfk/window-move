use super::{tr, Language};
use std::{fmt, io};

// Keep the diagnostic shown by CLI callers. GUI callers resolve it only
// when presenting the error, including failures carried by a batch.
#[derive(Debug)]
pub(crate) struct Diagnostic {
    original: Language,
    cn: &'static str,
    tw: &'static str,
    en: &'static str,
}

impl Diagnostic {
    fn message(&self, language: Language) -> &'static str {
        match language {
            Language::ZhCn => self.cn,
            Language::ZhTw => self.tw,
            Language::En => self.en,
        }
    }
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message(self.original))
    }
}

impl std::error::Error for Diagnostic {}

pub(crate) fn describe(language: Language, error: &io::Error) -> String {
    if let Some(code) = error.raw_os_error() {
        return tr(language, "windows_error").replace("{code}", &code.to_string());
    }
    match error
        .get_ref()
        .and_then(|cause| cause.downcast_ref::<Diagnostic>())
    {
        Some(diagnostic) => diagnostic.message(language).into(),
        None => error.to_string(),
    }
}

pub(crate) const STALE: Diagnostic = Diagnostic {
    original: Language::ZhCn,
    cn: "目标窗口已失效",
    tw: "目標視窗已失效",
    en: "Target window is no longer available",
};
pub(crate) const SMALL_SCREEN: Diagnostic = Diagnostic {
    original: Language::ZhCn,
    cn: "目标屏幕可用区域过小",
    tw: "目標螢幕的可用區域太小",
    en: "The target work area is too small",
};
pub(crate) const RESTORE_FIRST: Diagnostic = Diagnostic {
    original: Language::ZhCn,
    cn: "请先还原窗口后再应用模板",
    tw: "請先還原視窗再套用範本",
    en: "Restore the window before applying a template",
};
pub(crate) const INVALID_BOUNDS: Diagnostic = Diagnostic {
    original: Language::ZhCn,
    cn: "窗口没有可用的还原位置，已跳过",
    tw: "視窗沒有可用的還原位置，已略過",
    en: "The window has no usable restore position and was skipped",
};
pub(crate) const NOT_ENOUGH: Diagnostic = Diagnostic {
    original: Language::ZhCn,
    cn: "当前屏幕没有足够的可排列普通窗口",
    tw: "目前螢幕沒有足夠的一般視窗可排列",
    en: "Too few normal windows on this screen",
};
pub(crate) const SCREEN_CHANGED: Diagnostic = Diagnostic {
    original: Language::ZhCn,
    cn: "目标屏幕已断开或发生变化",
    tw: "目標螢幕已中斷連線或變更",
    en: "The target screen changed or disconnected",
};
pub(crate) const ARRANGE_STALE: Diagnostic = Diagnostic {
    original: Language::ZhCn,
    cn: "排列目标中有窗口已失效，已取消",
    tw: "有視窗已失效，已取消排列",
    en: "A window disappeared. Arrangement cancelled",
};
pub(crate) const ARRANGE_CHANGED: Diagnostic = Diagnostic {
    original: Language::ZhCn,
    cn: "排列目标中有窗口状态已改变，已取消",
    tw: "有視窗狀態已變更，已取消排列",
    en: "A window changed state. Arrangement cancelled",
};
pub(crate) const POSITION_CHANGED: Diagnostic = Diagnostic {
    original: Language::ZhCn,
    cn: "窗口位置已变化，请重新选择",
    tw: "視窗位置已變更，請重新選取",
    en: "Window position changed. Select the window again",
};
pub(crate) const ARRANGE_STOPPED: Diagnostic = Diagnostic {
    original: Language::ZhCn,
    cn: "目标窗口已失效，已停止排列",
    tw: "目標視窗已失效，已停止排列",
    en: "The target window disappeared. Arrangement stopped",
};
pub(crate) const POSITION_FAILED: Diagnostic = Diagnostic {
    original: Language::ZhCn,
    cn: "设置窗口位置后校验失败",
    tw: "無法確認視窗位置",
    en: "Could not verify the new window position",
};
pub(crate) const HOTKEY_WINDOW: Diagnostic = Diagnostic {
    original: Language::ZhCn,
    cn: "全局快捷键窗口不可用",
    tw: "全域快速鍵視窗無法使用",
    en: "Global hotkey window unavailable",
};
pub(crate) const MANAGER_MISSING: Diagnostic = Diagnostic {
    original: Language::ZhCn,
    cn: "无法定位管理器窗口",
    tw: "找不到管理器視窗",
    en: "Cannot locate the manager window",
};
pub(crate) const MINIMIZE_FAILED: Diagnostic = Diagnostic {
    original: Language::ZhCn,
    cn: "管理器未能最小化",
    tw: "無法將管理器最小化",
    en: "Could not minimize the manager",
};
pub(crate) const FOCUS_DENIED: Diagnostic = Diagnostic {
    original: Language::ZhCn,
    cn: "Windows 未允许切换到前台",
    tw: "Windows 不允許切換到前景",
    en: "Windows denied foreground focus",
};
pub(crate) const READ_POSITION: Diagnostic = Diagnostic {
    original: Language::ZhCn,
    cn: "无法读取窗口位置",
    tw: "無法讀取視窗位置",
    en: "Cannot read window position",
};
pub(crate) const SCREEN_LOST: Diagnostic = Diagnostic {
    original: Language::ZhCn,
    cn: "窗口原屏已断开或变化",
    tw: "視窗原來的螢幕已中斷連線或變更",
    en: "The original screen changed or disconnected",
};
pub(crate) const RESTORE_FAILED: Diagnostic = Diagnostic {
    original: Language::ZhCn,
    cn: "Windows 未能完整恢复窗口位置和状态",
    tw: "Windows 無法完整還原視窗位置與狀態",
    en: "Windows could not fully restore the window position and state",
};
pub(crate) const EMPTY_BATCH: Diagnostic = Diagnostic {
    original: Language::ZhCn,
    cn: "没有可移动的窗口",
    tw: "沒有可移動的視窗",
    en: "No windows to move",
};
pub(crate) const STALE_BATCH: Diagnostic = Diagnostic {
    original: Language::ZhCn,
    cn: "目标窗口已失效，已取消整组操作",
    tw: "目標視窗已失效，已取消整批操作",
    en: "A target window disappeared. Batch cancelled",
};
pub(crate) const PREVIEW_CHANGED: Diagnostic = Diagnostic {
    original: Language::ZhCn,
    cn: "窗口或屏幕已变化，请重新预览",
    tw: "視窗或螢幕已變更，請重新預覽",
    en: "A window or screen changed. Preview again",
};
pub(crate) const ACTIVATE_DENIED: Diagnostic = Diagnostic {
    original: Language::ZhCn,
    cn: "Windows 拒绝激活目标窗口",
    tw: "Windows 拒絕啟動目標視窗",
    en: "Windows denied window activation",
};
pub(crate) const STALE_HANDLE: Diagnostic = Diagnostic {
    original: Language::En,
    cn: "窗口句柄已失效",
    tw: "視窗控制代碼已失效",
    en: "stale window handle",
};
pub(crate) const RESTORE_MOVE: Diagnostic = Diagnostic {
    original: Language::En,
    cn: "移动前无法还原窗口",
    tw: "移動前無法還原視窗",
    en: "could not restore window for movement",
};
pub(crate) const READ_MOVED: Diagnostic = Diagnostic {
    original: Language::En,
    cn: "无法读取移动后的窗口位置",
    tw: "無法讀取移動後的視窗位置",
    en: "cannot read window after move",
};
pub(crate) const SCREEN_RANGE: Diagnostic = Diagnostic {
    original: Language::En,
    cn: "屏幕编号超出范围",
    tw: "螢幕編號超出範圍",
    en: "screen index out of range",
};
pub(crate) const MANAGER_DISABLED: Diagnostic = Diagnostic {
    original: Language::En,
    cn: "无法对管理器执行该操作",
    tw: "無法對管理器執行此操作",
    en: "manager window actions are disabled",
};
pub(crate) const VERIFY_TOPMOST: Diagnostic = Diagnostic {
    original: Language::En,
    cn: "无法确认窗口置顶状态",
    tw: "無法確認視窗置頂狀態",
    en: "could not verify topmost change",
};
pub(crate) const NO_DISPLAY: Diagnostic = Diagnostic {
    original: Language::En,
    cn: "没有可用屏幕",
    tw: "沒有可用的螢幕",
    en: "no display available",
};
pub(crate) const ALREADY_VISIBLE: Diagnostic = Diagnostic {
    original: Language::ZhCn,
    cn: "窗口已可见或状态改变，无需找回",
    tw: "視窗已顯示或狀態已變更，無需尋回",
    en: "The window is visible or has changed state",
};
pub(crate) const NO_DESTINATION: Diagnostic = Diagnostic {
    original: Language::ZhCn,
    cn: "目标屏幕已断开、发生变化或鼠标不在任何屏幕上",
    tw: "目標螢幕已中斷連線、變更或指標不在螢幕上",
    en: "The screen changed, disconnected or does not contain the pointer",
};
pub(crate) const WRONG_SCREEN: Diagnostic = Diagnostic {
    original: Language::ZhCn,
    cn: "窗口没有移到指定屏幕",
    tw: "視窗未移至指定螢幕",
    en: "The window did not move to the requested screen",
};
pub(crate) const FOREGROUND_GONE: Diagnostic = Diagnostic {
    original: Language::ZhCn,
    cn: "前台窗口已失效，未移动",
    tw: "前景視窗已失效，未移動",
    en: "The foreground window is no longer available",
};
pub(crate) const FOREGROUND_MANAGER: Diagnostic = Diagnostic {
    original: Language::ZhCn,
    cn: "前台是管理器窗口，未移动",
    tw: "前景視窗是管理器，未移動",
    en: "The manager is in the foreground. No window moved",
};
pub(crate) const POINTER_UNKNOWN: Diagnostic = Diagnostic {
    original: Language::ZhCn,
    cn: "无法确定鼠标所在屏幕，未移动",
    tw: "無法判斷指標所在螢幕，未移動",
    en: "Cannot determine the pointer screen",
};
pub(crate) const FOREGROUND_CHANGED: Diagnostic = Diagnostic {
    original: Language::ZhCn,
    cn: "前台窗口已切换，未移动",
    tw: "前景視窗已切換，未移動",
    en: "The foreground window changed. No window moved",
};
pub(crate) const POINTER_MOVE_FAILED: Diagnostic = Diagnostic {
    original: Language::ZhCn,
    cn: "窗口没有移到鼠标所在屏幕",
    tw: "視窗未移至指標所在螢幕",
    en: "The window did not move to the pointer screen",
};
pub(crate) const HIDE_DENIED: Diagnostic = Diagnostic {
    original: Language::ZhCn,
    cn: "Windows 拒绝隐藏目标窗口",
    tw: "Windows 拒絕隱藏目標視窗",
    en: "Windows denied hiding the window",
};
