use super::ffi::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetModuleHandleW, GetSystemMetrics, LoadImageW,
    PostMessageW, RegisterClassW, SetForegroundWindow, WndClassW,
};
use crate::hidden::{HiddenId, HiddenWindow, Visibility};
use crate::i18n::{self, Language};
use std::io;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{LazyLock, Mutex, OnceLock};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_REALTIME, NIF_TIP, NIIF_INFO,
    NIIF_NOSOUND, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, GetCursorPos, RegisterWindowMessageW,
    SetMenuDefaultItem, TrackPopupMenu, HICON, MF_GRAYED, MF_POPUP, MF_SEPARATOR, MF_STRING,
    TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON, WM_COMMAND, WM_DESTROY, WM_ENDSESSION,
    WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_RBUTTONUP,
};

const WM_USER: u32 = 0x0400;
const TRAY_CALLBACK: u32 = WM_USER + 2;
const WM_NULL: u32 = 0x0000;
const TRAY_ICON_ID: u32 = 1;
const MENU_OPEN_ID: usize = 1;
const MENU_CHECK_UPDATE_ID: usize = 2;
const MENU_EXIT_ID: usize = 3;
const MENU_RESTORE_ALL_ID: isize = 5;
const MENU_HIDDEN_FIRST_ID: isize = 100;
const IMAGE_ICON: u32 = 1;
const LR_SHARED: u32 = 0x8000;
const SM_CXSMICON: i32 = 49;
const APP_ICON: *const u16 = 1 as *const u16;
const TRAY_TIP: &str = "Window Move";
const TRAY_CLASS: &str = "WindowMoveTray\0";

static TRAY_WINDOW: AtomicUsize = AtomicUsize::new(0);
static TRAY_LANGUAGE: Mutex<Language> = Mutex::new(Language::En);
#[derive(Clone, Default)]
struct HiddenSnapshot {
    entries: Vec<HiddenWindow>,
    privacy: crate::settings::PrivacyMode,
    retry_ledger: bool,
}

static TRAY_HIDDEN: LazyLock<Mutex<HiddenSnapshot>> =
    LazyLock::new(|| Mutex::new(HiddenSnapshot::default()));
static TRAY_EVENTS: LazyLock<super::NativeEvents<TrayEvent>> =
    LazyLock::new(super::NativeEvents::new);
static TASKBAR_CREATED: OnceLock<u32> = OnceLock::new();

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrayEvent {
    Show,
    CheckUpdate,
    AvailabilityChanged(bool),
    Exit,
    ReconcileHidden,
    RestoreHidden(Vec<HiddenId>, bool),
}

pub fn set_language(language: Language) {
    if let Ok(mut guard) = TRAY_LANGUAGE.lock() {
        *guard = language;
    }
}

pub fn set_hidden_windows(
    entries: Vec<HiddenWindow>,
    privacy: crate::settings::PrivacyMode,
    retry_ledger: bool,
) {
    if let Ok(mut guard) = TRAY_HIDDEN.lock() {
        *guard = HiddenSnapshot {
            entries,
            privacy,
            retry_ledger,
        };
    }
}

fn hidden_snapshot() -> HiddenSnapshot {
    TRAY_HIDDEN
        .lock()
        .map(|guard| guard.clone())
        .unwrap_or_default()
}

/// The watcher only signals a change. Never hold the snapshot lock across Win32 calls.
pub(crate) fn hidden_changed() -> bool {
    let snapshot = hidden_snapshot();
    snapshot.retry_ledger
        || snapshot
            .entries
            .iter()
            .any(|entry| match super::hidden::probe_hidden(entry) {
                Ok(Visibility::Visible) => true,
                Ok(Visibility::Hidden) => !entry.active(),
                Err(failure) => entry.failure.as_ref() != Some(&failure),
            })
}

fn menu_snapshot() -> HiddenSnapshot {
    let mut snapshot = hidden_snapshot();
    if !snapshot.entries.is_empty() || snapshot.retry_ledger {
        snapshot
            .entries
            .retain(|entry| super::hidden::probe_hidden(entry) == Ok(Visibility::Hidden));
        TRAY_EVENTS.send(TrayEvent::ReconcileHidden);
    }
    snapshot
}

#[cfg(test)]
pub(crate) fn test_hidden_menu() -> (Vec<HiddenId>, Option<TrayEvent>) {
    let snapshot = menu_snapshot();
    let ids = snapshot.entries.iter().map(HiddenWindow::id).collect();
    (
        ids,
        event_for_menu_id(MENU_HIDDEN_FIRST_ID as i32, &snapshot.entries),
    )
}

#[cfg(test)]
pub(crate) fn test_next_event() -> Option<TrayEvent> {
    use iced::futures::{FutureExt, StreamExt};
    TRAY_EVENTS.stream().next().now_or_never().flatten()
}

pub fn subscription() -> iced::Subscription<TrayEvent> {
    iced::Subscription::run(|| TRAY_EVENTS.stream())
}

fn utf16(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn taskbar_created_message() -> u32 {
    *TASKBAR_CREATED
        .get_or_init(|| unsafe { RegisterWindowMessageW(PCWSTR(utf16("TaskbarCreated").as_ptr())) })
}

pub(super) fn menu_labels(language: Language) -> [&'static str; 3] {
    [
        i18n::tr(language, "tray_open"),
        i18n::tr(language, "check_update"),
        i18n::tr(language, "tray_exit"),
    ]
}

pub(crate) fn current_menu_labels() -> [&'static str; 3] {
    let language = TRAY_LANGUAGE
        .lock()
        .map(|guard| *guard)
        .unwrap_or(Language::En);
    menu_labels(language)
}

fn event_for_menu_id(id: i32, entries: &[HiddenWindow]) -> Option<TrayEvent> {
    const OPEN: i32 = MENU_OPEN_ID as i32;
    const CHECK_UPDATE: i32 = MENU_CHECK_UPDATE_ID as i32;
    const EXIT: i32 = MENU_EXIT_ID as i32;
    const RESTORE_ALL: i32 = MENU_RESTORE_ALL_ID as i32;
    match id {
        OPEN => Some(TrayEvent::Show),
        CHECK_UPDATE => Some(TrayEvent::CheckUpdate),
        EXIT => Some(TrayEvent::Exit),
        RESTORE_ALL if !entries.is_empty() => Some(TrayEvent::RestoreHidden(
            entries.iter().map(HiddenWindow::id).collect(),
            false,
        )),
        id if id >= MENU_HIDDEN_FIRST_ID as i32 => {
            let index = (id - MENU_HIDDEN_FIRST_ID as i32) as usize;
            entries
                .get(index)
                .map(|entry| TrayEvent::RestoreHidden(vec![entry.id()], true))
        }
        _ => None,
    }
}

pub(super) fn icon_data(hwnd: usize, icon: HICON) -> NOTIFYICONDATAW {
    let mut data = NOTIFYICONDATAW::default();
    data.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    data.hWnd = HWND(hwnd as *mut core::ffi::c_void);
    data.uID = TRAY_ICON_ID;
    data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    data.uCallbackMessage = TRAY_CALLBACK;
    data.hIcon = icon;
    for (index, unit) in utf16(TRAY_TIP)
        .into_iter()
        .take(data.szTip.len())
        .enumerate()
    {
        data.szTip[index] = unit;
    }
    data
}

// A live callback window does not imply that Explorer still has our icon.
// Retry a missing icon, including after starting before the Windows shell.
pub fn ensure_icon() -> bool {
    let hwnd = TRAY_WINDOW.load(Ordering::SeqCst);
    if hwnd == 0 || taskbar_created_message() == 0 {
        return false;
    }
    let icon = tray_icon();
    if icon.is_invalid() {
        return false;
    }
    let data = icon_data(hwnd, icon);
    unsafe {
        Shell_NotifyIconW(NIM_MODIFY, &data).as_bool()
            || Shell_NotifyIconW(NIM_ADD, &data).as_bool()
    }
}

fn restore_icon() {
    TRAY_EVENTS.send(TrayEvent::AvailabilityChanged(ensure_icon()));
}

pub fn show_hint(message: &str) -> bool {
    let hwnd = TRAY_WINDOW.load(Ordering::SeqCst);
    let mut data = icon_data(hwnd, HICON::default());
    data.uFlags = NIF_INFO | NIF_REALTIME;
    data.dwInfoFlags = NIIF_INFO | NIIF_NOSOUND;
    for (dest, unit) in data.szInfoTitle.iter_mut().zip(TRAY_TIP.encode_utf16()) {
        *dest = unit;
    }
    for (dest, unit) in data.szInfo.iter_mut().take(255).zip(message.encode_utf16()) {
        *dest = unit;
    }
    unsafe { Shell_NotifyIconW(NIM_MODIFY, &data).as_bool() }
}

fn remove_icon(hwnd: usize) {
    let mut data = NOTIFYICONDATAW::default();
    data.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    data.hWnd = HWND(hwnd as *mut core::ffi::c_void);
    data.uID = TRAY_ICON_ID;
    let _ = unsafe { Shell_NotifyIconW(NIM_DELETE, &data) };
}

fn tray_icon() -> HICON {
    let size = unsafe { GetSystemMetrics(SM_CXSMICON) }.max(0);
    let module = unsafe { GetModuleHandleW(std::ptr::null()) };
    HICON(
        unsafe { LoadImageW(module, APP_ICON, IMAGE_ICON, size, size, LR_SHARED) }
            as *mut core::ffi::c_void,
    )
}

unsafe extern "system" fn tray_proc(
    hwnd: usize,
    message: u32,
    wparam: usize,
    lparam: isize,
) -> isize {
    if message != WM_NULL && message == taskbar_created_message() {
        restore_icon();
        return 1;
    }
    if message == WM_ENDSESSION && wparam != 0 {
        TRAY_EVENTS.send(TrayEvent::Exit);
        return 0;
    }
    if message == WM_COMMAND && lparam == 0 {
        if let Some(event) = event_for_menu_id(wparam as i32, &[]) {
            TRAY_EVENTS.send(event);
        }
        return 0;
    }
    if message == WM_DESTROY && TRAY_WINDOW.swap(0, Ordering::SeqCst) == hwnd {
        remove_icon(hwnd);
        TRAY_EVENTS.send(TrayEvent::AvailabilityChanged(false));
        return 0;
    }
    if message == TRAY_CALLBACK {
        let mouse = (lparam as u32) & 0xffff;
        match mouse {
            WM_LBUTTONUP | WM_LBUTTONDBLCLK => TRAY_EVENTS.send(TrayEvent::Show),
            WM_RBUTTONUP => open_menu(hwnd),
            _ => {}
        }
        return 0;
    }
    unsafe { DefWindowProcW(hwnd, message, wparam, lparam) }
}

fn open_menu(hwnd: usize) {
    let Ok(menu) = (unsafe { CreatePopupMenu() }) else {
        return;
    };
    let labels = current_menu_labels();
    for (id, label) in [(MENU_OPEN_ID, labels[0]), (MENU_CHECK_UPDATE_ID, labels[1])] {
        let text = utf16(label);
        let _ = unsafe { AppendMenuW(menu, MF_STRING, id, PCWSTR(text.as_ptr())) };
    }
    let _ = unsafe { AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null()) };
    let snapshot = menu_snapshot();
    let hidden = &snapshot.entries;
    let privacy = snapshot.privacy;
    let language = TRAY_LANGUAGE
        .lock()
        .map(|guard| *guard)
        .unwrap_or(Language::En);
    if let Ok(submenu) = unsafe { CreatePopupMenu() } {
        if hidden.is_empty() {
            let empty = utf16(i18n::tr(language, "tray_hidden_empty"));
            let _ =
                unsafe { AppendMenuW(submenu, MF_STRING | MF_GRAYED, 0, PCWSTR(empty.as_ptr())) };
        }
        for (index, entry) in hidden.iter().enumerate() {
            let label = format!(
                "{} · {}",
                truncate_menu_title(&entry.display_title(privacy), 42),
                i18n::tr(language, "tray_hidden_screen")
                    .replace("{screen}", &(entry.screen_index + 1).to_string())
            );
            let text = utf16(&label);
            let _ = unsafe {
                AppendMenuW(
                    submenu,
                    MF_STRING,
                    (MENU_HIDDEN_FIRST_ID as usize + index) as usize,
                    PCWSTR(text.as_ptr()),
                )
            };
        }
        if !hidden.is_empty() {
            let _ = unsafe { AppendMenuW(submenu, MF_SEPARATOR, 0, PCWSTR::null()) };
            let restore_all = utf16(i18n::tr(language, "tray_restore_all"));
            let _ = unsafe {
                AppendMenuW(
                    submenu,
                    MF_STRING,
                    MENU_RESTORE_ALL_ID as usize,
                    PCWSTR(restore_all.as_ptr()),
                )
            };
        }
        let sub_label = utf16(i18n::tr(language, "tray_hidden"));
        let _ = unsafe {
            AppendMenuW(
                menu,
                MF_POPUP,
                submenu.0 as usize,
                PCWSTR(sub_label.as_ptr()),
            )
        };
        let _ = unsafe { AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null()) };
    }
    let exit = utf16(labels[2]);
    let _ = unsafe { AppendMenuW(menu, MF_STRING, MENU_EXIT_ID, PCWSTR(exit.as_ptr())) };
    let _ = unsafe { SetMenuDefaultItem(menu, MENU_OPEN_ID as u32, 0) };
    let mut position = POINT::default();
    let located = unsafe { GetCursorPos(&mut position) }.is_ok();
    unsafe { SetForegroundWindow(hwnd) };
    if located {
        // Return the command synchronously so even a nested menu or a concurrent
        // refresh cannot rebind its row numbers to another snapshot.
        let command = unsafe {
            TrackPopupMenu(
                menu,
                TPM_RIGHTBUTTON | TPM_RETURNCMD | TPM_NONOTIFY,
                position.x,
                position.y,
                None,
                HWND(hwnd as *mut core::ffi::c_void),
                None,
            )
            .0
        };
        if let Some(event) = event_for_menu_id(command, hidden) {
            TRAY_EVENTS.send(event);
        }
    }
    unsafe { PostMessageW(hwnd, WM_NULL, 0, 0) };
    let _ = unsafe { DestroyMenu(menu) };
}

fn truncate_menu_title(title: &str, max_chars: usize) -> String {
    if title.chars().count() <= max_chars {
        return title.to_string();
    }
    let mut out: String = title.chars().take(max_chars.saturating_sub(3)).collect();
    out.push_str("...");
    out
}

pub struct Tray {
    hwnd: usize,
}

impl Tray {
    pub fn detached() -> Self {
        TRAY_EVENTS.send(TrayEvent::AvailabilityChanged(false));
        Self { hwnd: 0 }
    }

    pub fn create(language: Language) -> io::Result<Self> {
        set_language(language);
        let instance = unsafe { GetModuleHandleW(std::ptr::null()) };
        let class_name = utf16(TRAY_CLASS);
        let class = WndClassW {
            style: 0,
            wnd_proc: Some(tray_proc),
            cls_extra: 0,
            wnd_extra: 0,
            instance,
            icon: 0,
            cursor: 0,
            background: 0,
            menu_name: std::ptr::null(),
            class_name: class_name.as_ptr(),
            small_icon: 0,
        };
        unsafe { RegisterClassW(&class) };
        let hwnd = unsafe {
            CreateWindowExW(
                0,
                class_name.as_ptr(),
                std::ptr::null(),
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                instance,
                std::ptr::null_mut(),
            )
        };
        if hwnd == 0 {
            return Err(io::Error::last_os_error());
        }
        TRAY_WINDOW.store(hwnd, Ordering::SeqCst);
        // Keep the broadcast receiver alive even if Explorer isn't ready yet.
        restore_icon();
        Ok(Self { hwnd })
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        if self.hwnd != 0
            && TRAY_WINDOW
                .compare_exchange(self.hwnd, 0, Ordering::SeqCst, Ordering::SeqCst)
                .is_ok()
        {
            remove_icon(self.hwnd);
            unsafe { DestroyWindow(self.hwnd) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcut_tray_keeps_each_command_until_the_ui_polls() {
        use iced::futures::{FutureExt, StreamExt};
        let mut events = TRAY_EVENTS.stream();
        assert!(events.next().now_or_never().is_none());
        TRAY_EVENTS.send(TrayEvent::Show);
        TRAY_EVENTS.send(TrayEvent::Exit);
        assert_eq!(events.next().now_or_never(), Some(Some(TrayEvent::Show)));
        assert_eq!(events.next().now_or_never(), Some(Some(TrayEvent::Exit)));
        assert!(events.next().now_or_never().is_none());
    }

    #[test]
    fn menu_ids_map_to_tray_events() {
        assert_eq!(event_for_menu_id(1, &[]), Some(TrayEvent::Show));
        assert_eq!(event_for_menu_id(2, &[]), Some(TrayEvent::CheckUpdate));
        assert_eq!(event_for_menu_id(3, &[]), Some(TrayEvent::Exit));
        assert_eq!(event_for_menu_id(0, &[]), None);
        assert_eq!(event_for_menu_id(4, &[]), None);
        assert_eq!(event_for_menu_id(5, &[]), None);
    }

    #[test]
    fn hidden_menu_binds_single_and_all_to_the_original_rows_and_generations() {
        let make = |hwnd| {
            HiddenWindow::from_capture(
                hwnd,
                7,
                "Fixture".into(),
                "app.exe".into(),
                0,
                1,
                crate::model::Rect::default(),
                crate::hidden::HiddenPlacement::default(),
                crate::model::WindowState::Normal,
                false,
            )
        };
        let original = [make(42), make(43)];
        let changed = [original[1].clone(), make(42)];
        let first = event_for_menu_id(100, &original).unwrap();
        assert_eq!(
            first,
            TrayEvent::RestoreHidden(vec![original[0].id()], true)
        );
        assert_ne!(Some(first.clone()), event_for_menu_id(100, &changed));
        assert_ne!(Some(first), event_for_menu_id(101, &changed));
        assert_eq!(event_for_menu_id(102, &original), None);
        assert_eq!(
            event_for_menu_id(5, &original),
            Some(TrayEvent::RestoreHidden(
                vec![original[0].id(), original[1].id()],
                false,
            ))
        );
    }

    #[test]
    fn menu_labels_cover_three_languages() {
        for language in [Language::ZhCn, Language::ZhTw, Language::En] {
            let labels = menu_labels(language);
            assert!(!labels.iter().any(|label| label.is_empty()));
            assert!(labels
                .iter()
                .all(|label| *label != i18n::tr(Language::En, "unknown")));
        }
        assert_ne!(menu_labels(Language::ZhCn), menu_labels(Language::En));
        assert_ne!(menu_labels(Language::ZhTw), menu_labels(Language::En));
    }

    #[test]
    fn icon_data_targets_tray_window_and_tip() {
        let data = icon_data(7, HICON(std::ptr::null_mut()));
        assert_eq!(data.cbSize, std::mem::size_of::<NOTIFYICONDATAW>() as u32);
        assert_eq!(data.hWnd.0 as usize, 7);
        assert_eq!(data.uID, TRAY_ICON_ID);
        assert_eq!(data.uCallbackMessage, TRAY_CALLBACK);
        let tip: String = String::from_utf16_lossy(
            &data
                .szTip
                .into_iter()
                .take_while(|&unit| unit != 0)
                .collect::<Vec<_>>(),
        );
        assert_eq!(tip, TRAY_TIP);
    }

    #[test]
    #[ignore = "creates a real tray icon"]
    fn tray_icon_survives_create_and_drop() {
        let tray = Tray::create(Language::En).expect("tray creation succeeds");
        assert!(ensure_icon());
        assert!(tray.hwnd != 0);
        assert_eq!(TRAY_WINDOW.load(Ordering::SeqCst), tray.hwnd);
        drop(tray);
        assert_eq!(TRAY_WINDOW.load(Ordering::SeqCst), 0);
    }
}
