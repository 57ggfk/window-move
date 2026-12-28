use super::ffi::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetModuleHandleW, GetSystemMetrics, LoadImageW,
    PostMessageW, RegisterClassW, SetForegroundWindow, WndClassW,
};
use crate::i18n::{self, Language};
use iced::futures::channel::mpsc::{self, Sender};
use iced::futures::StreamExt;
use std::io;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, GetCursorPos, RegisterWindowMessageW,
    SetMenuDefaultItem, TrackPopupMenu, HICON, MF_SEPARATOR, MF_STRING, TPM_RETURNCMD,
    TPM_RIGHTBUTTON, WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_RBUTTONUP,
};

const WM_USER: u32 = 0x0400;
const TRAY_CALLBACK: u32 = WM_USER + 2;
const WM_NULL: u32 = 0x0000;
const TRAY_ICON_ID: u32 = 1;
const MENU_OPEN_ID: usize = 1;
const MENU_CHECK_UPDATE_ID: usize = 2;
const MENU_EXIT_ID: usize = 3;
const IMAGE_ICON: u32 = 1;
const LR_SHARED: u32 = 0x8000;
const SM_CXSMICON: i32 = 49;
const APP_ICON: *const u16 = 1 as *const u16;
const TRAY_TIP: &str = "Window Move";
const TRAY_CLASS: &str = "WindowMoveTray\0";

static TRAY_WINDOW: AtomicUsize = AtomicUsize::new(0);
static TRAY_LANGUAGE: Mutex<Language> = Mutex::new(Language::En);
static TRAY_SENDER: Mutex<Option<Sender<TrayEvent>>> = Mutex::new(None);
static TASKBAR_CREATED: OnceLock<u32> = OnceLock::new();

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayEvent {
    Show,
    CheckUpdate,
    Exit,
}

pub fn set_language(language: Language) {
    if let Ok(mut guard) = TRAY_LANGUAGE.lock() {
        *guard = language;
    }
}

pub fn subscription() -> iced::Subscription<TrayEvent> {
    iced::Subscription::run(tray_stream)
}

fn tray_stream() -> impl iced::futures::Stream<Item = TrayEvent> {
    iced::futures::stream::unfold((), |()| async move {
        let (sender, mut receiver) = mpsc::channel(8);
        set_tray_sender(sender);
        loop {
            match receiver.next().await {
                Some(event) => return Some((event, ())),
                None => return None,
            }
        }
    })
}

fn set_tray_sender(sender: Sender<TrayEvent>) {
    if let Ok(mut guard) = TRAY_SENDER.lock() {
        *guard = Some(sender);
    }
}

fn take_tray_sender() -> Option<Sender<TrayEvent>> {
    TRAY_SENDER.lock().ok().and_then(|mut guard| guard.take())
}

fn send_tray_event(event: TrayEvent) {
    if let Some(mut sender) = take_tray_sender() {
        let _ = sender.try_send(event);
    }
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

pub(super) fn event_for_menu_id(id: i32) -> Option<TrayEvent> {
    const OPEN: i32 = MENU_OPEN_ID as i32;
    const CHECK_UPDATE: i32 = MENU_CHECK_UPDATE_ID as i32;
    const EXIT: i32 = MENU_EXIT_ID as i32;
    match id {
        OPEN => Some(TrayEvent::Show),
        CHECK_UPDATE => Some(TrayEvent::CheckUpdate),
        EXIT => Some(TrayEvent::Exit),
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

fn add_icon(hwnd: usize) -> io::Result<()> {
    let icon = tray_icon();
    if icon.is_invalid() {
        return Err(io::Error::last_os_error());
    }
    let data = icon_data(hwnd, icon);
    if !unsafe { Shell_NotifyIconW(NIM_ADD, &data) }.as_bool() {
        return Err(io::Error::last_os_error());
    }
    Ok(())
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
    if message == taskbar_created_message() {
        let _ = add_icon(hwnd);
        return 1;
    }
    if message == TRAY_CALLBACK {
        let mouse = (lparam as u32) & 0xffff;
        match mouse {
            WM_LBUTTONUP | WM_LBUTTONDBLCLK => send_tray_event(TrayEvent::Show),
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
    let language = TRAY_LANGUAGE
        .lock()
        .map(|guard| *guard)
        .unwrap_or(Language::En);
    let labels = menu_labels(language);
    let entries = [
        (MENU_OPEN_ID, labels[0]),
        (MENU_CHECK_UPDATE_ID, labels[1]),
        (MENU_EXIT_ID, labels[2]),
    ];
    for (id, label) in entries {
        let text = utf16(label);
        let _ = unsafe { AppendMenuW(menu, MF_STRING, id, PCWSTR(text.as_ptr())) };
    }
    let _ = unsafe { AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null()) };
    let _ = unsafe { SetMenuDefaultItem(menu, MENU_OPEN_ID as u32, 0) };
    let mut position = POINT::default();
    let located = unsafe { GetCursorPos(&mut position) }.is_ok();
    unsafe { SetForegroundWindow(hwnd) };
    let command = if located {
        unsafe {
            TrackPopupMenu(
                menu,
                TPM_RIGHTBUTTON | TPM_RETURNCMD,
                position.x,
                position.y,
                None,
                HWND(hwnd as *mut core::ffi::c_void),
                None,
            )
        }
        .0
    } else {
        0
    };
    unsafe { PostMessageW(hwnd, WM_NULL, 0, 0) };
    let _ = unsafe { DestroyMenu(menu) };
    if let Some(event) = event_for_menu_id(command) {
        send_tray_event(event);
    }
}

pub struct Tray {
    hwnd: usize,
}

impl Tray {
    pub fn detached() -> Self {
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
        if let Err(error) = add_icon(hwnd) {
            unsafe { DestroyWindow(hwnd) };
            return Err(error);
        }
        TRAY_WINDOW.store(hwnd, Ordering::SeqCst);
        Ok(Self { hwnd })
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        if self.hwnd != 0 {
            remove_icon(self.hwnd);
            unsafe { DestroyWindow(self.hwnd) };
            let _ = TRAY_WINDOW.compare_exchange(self.hwnd, 0, Ordering::SeqCst, Ordering::SeqCst);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_ids_map_to_tray_events() {
        assert_eq!(event_for_menu_id(1), Some(TrayEvent::Show));
        assert_eq!(event_for_menu_id(2), Some(TrayEvent::CheckUpdate));
        assert_eq!(event_for_menu_id(3), Some(TrayEvent::Exit));
        assert_eq!(event_for_menu_id(0), None);
        assert_eq!(event_for_menu_id(4), None);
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
        assert!(tray.hwnd != 0);
        assert_eq!(TRAY_WINDOW.load(Ordering::SeqCst), tray.hwnd);
        drop(tray);
        assert_eq!(TRAY_WINDOW.load(Ordering::SeqCst), 0);
    }
}
