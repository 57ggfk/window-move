use super::ffi::{
    raw_to_rect, CreateMutexW, CreateWindowExW, DefWindowProcW, DestroyWindow, FindWindowW,
    GetForegroundWindow, GetModuleHandleW, GetWindowRect, IsIconic, IsWindow, IsWindowVisible,
    RawRect, RegisterClassW, RegisterHotKey, ReleaseMutex, SetForegroundWindow, SetWindowPos,
    ShowWindow, UnregisterHotKey, WndClassW, ERROR_ALREADY_EXISTS, ERROR_HOTKEY_ALREADY_EXISTS,
    HWND_MESSAGE, WM_HOTKEY,
};
use super::screens::{cursor_position, enumerate_screens};
use crate::global_hotkey::{HotKey, MOVE_FOREGROUND_ID, TOGGLE_ID};
use crate::model::Rect;
use std::ffi::c_void;
use std::io;
use std::mem;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

fn utf16(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

const WM_USER: u32 = 0x0400;
const WM_ACTIVATE_MANAGER: u32 = WM_USER + 1;
const WM_SETTINGCHANGE: u32 = 0x001A;
static ACTIVATION_WINDOW: AtomicUsize = AtomicUsize::new(0);
static SYSTEM_THEME_SENDER: Mutex<Option<iced::futures::channel::mpsc::Sender<()>>> =
    Mutex::new(None);

pub fn set_system_theme_sender(sender: iced::futures::channel::mpsc::Sender<()>) {
    if let Ok(mut guard) = SYSTEM_THEME_SENDER.lock() {
        *guard = Some(sender);
    }
}

fn take_system_theme_sender() -> Option<iced::futures::channel::mpsc::Sender<()>> {
    SYSTEM_THEME_SENDER
        .lock()
        .ok()
        .and_then(|mut guard| guard.take())
}

struct Singleton {
    handle: *mut c_void,
}

impl Singleton {
    fn acquire() -> io::Result<Self> {
        let name = utf16("Local\\WindowMoveSingleInstance\0");
        let handle = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
        if handle.is_null() {
            return Err(io::Error::last_os_error());
        }
        let error = io::Error::last_os_error().raw_os_error();
        if error == Some(ERROR_ALREADY_EXISTS as i32) {
            unsafe { super::ffi::CloseHandle(handle) };
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "another instance is running",
            ));
        }
        if error != Some(0) {
            unsafe { super::ffi::CloseHandle(handle) };
            return Err(io::Error::last_os_error());
        }
        Ok(Self { handle })
    }
}

impl Drop for Singleton {
    fn drop(&mut self) {
        unsafe {
            ReleaseMutex(self.handle);
            super::ffi::CloseHandle(self.handle);
        }
    }
}

unsafe extern "system" fn hotkey_proc(
    hwnd: usize,
    message: u32,
    wparam: usize,
    lparam: isize,
) -> isize {
    match message {
        WM_HOTKEY if wparam == TOGGLE_ID as usize => {
            if let Some(mut sender) = crate::global_hotkey::take_sender() {
                let _ = sender.try_send(());
            }
            0
        }
        WM_HOTKEY if wparam == MOVE_FOREGROUND_ID as usize => {
            if let Some(mut sender) = crate::global_hotkey::take_move_foreground_sender() {
                let _ = sender.try_send(());
            }
            0
        }
        WM_ACTIVATE_MANAGER => {
            if let Some(mut sender) = crate::global_hotkey::take_sender() {
                let _ = sender.try_send(());
            }
            0
        }
        WM_SETTINGCHANGE => {
            if let Some(mut sender) = take_system_theme_sender() {
                let _ = sender.try_send(());
            }
            0
        }
        _ => DefWindowProcW(hwnd, message, wparam, lparam),
    }
}

pub struct GlobalHotKey {
    singleton: Option<Singleton>,
    hwnd: usize,
}

impl GlobalHotKey {
    pub fn new() -> io::Result<Self> {
        let singleton = Singleton::acquire().ok();
        let instance = unsafe { GetModuleHandleW(std::ptr::null()) };
        let class_name = utf16("WindowMoveHotkey\0");
        let class = WndClassW {
            style: 0,
            wnd_proc: Some(hotkey_proc),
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
                HWND_MESSAGE,
                0,
                instance,
                std::ptr::null_mut(),
            )
        };
        if hwnd == 0 {
            return Err(io::Error::last_os_error());
        }
        ACTIVATION_WINDOW.store(hwnd, Ordering::SeqCst);
        Ok(Self { singleton, hwnd })
    }

    pub fn is_primary(&self) -> bool {
        self.singleton.is_some()
    }

    pub fn register(&self, id: i32, hotkey: Option<HotKey>) -> io::Result<()> {
        unsafe { UnregisterHotKey(self.hwnd, id) };
        let Some(hotkey) = hotkey else {
            return Ok(());
        };
        if unsafe { RegisterHotKey(self.hwnd, id, hotkey.flags(), hotkey.key) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }
}

pub fn register_saved_hotkey(toggle: &GlobalHotKey) -> io::Result<()> {
    let config = crate::settings::load();
    let mut error = None;
    for (id, hotkey, name) in [
        (TOGGLE_ID, config.toggle, "唤出/隐藏"),
        (MOVE_FOREGROUND_ID, config.move_foreground, "前台窗口移屏"),
    ] {
        let result = match hotkey {
            Some(hotkey) => match toggle.register(id, Some(hotkey)) {
                Ok(()) => Ok(()),
                Err(error) if error.raw_os_error() == Some(ERROR_HOTKEY_ALREADY_EXISTS as i32) => {
                    let _ = toggle.register(id, None);
                    eprintln!("{name}全局快捷键 {} 已被占用，已停用", hotkey);
                    Ok(())
                }
                Err(error) => Err(error),
            },
            None => toggle.register(id, None),
        };
        if let Err(failure) = result {
            error = Some(failure);
        }
    }
    match error {
        Some(error) => Err(error),
        None => Ok(()),
    }
}

pub fn register_global_hotkey(id: i32, hotkey: Option<HotKey>) -> io::Result<()> {
    let hwnd = ACTIVATION_WINDOW.load(Ordering::SeqCst);
    if hwnd == 0 || unsafe { IsWindow(hwnd) } == 0 {
        return Err(io::Error::other("全局快捷键窗口不可用"));
    }
    unsafe { UnregisterHotKey(hwnd, id) };
    let Some(hotkey) = hotkey else {
        return Ok(());
    };
    if unsafe { RegisterHotKey(hwnd, id, hotkey.flags(), hotkey.key) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

impl Drop for GlobalHotKey {
    fn drop(&mut self) {
        unsafe {
            UnregisterHotKey(self.hwnd, TOGGLE_ID);
            UnregisterHotKey(self.hwnd, MOVE_FOREGROUND_ID);
            if ACTIVATION_WINDOW
                .compare_exchange(self.hwnd, 0, Ordering::SeqCst, Ordering::SeqCst)
                .is_ok()
            {
                DestroyWindow(self.hwnd);
            }
        }
    }
}

pub fn recall_with_window(hwnd: usize) -> io::Result<()> {
    let point = cursor_position()?;
    let screens = enumerate_screens()?;
    let screen = screens
        .iter()
        .find(|screen| screen.rect.contains(point.0, point.1))
        .or_else(|| screens.iter().find(|screen| screen.primary))
        .or_else(|| screens.first())
        .ok_or_else(|| io::Error::other("no display available"))?;
    let width = hwnd_rect(hwnd)
        .map(|rect| rect.width())
        .unwrap_or(1080)
        .min(screen.rect.width());
    let height = hwnd_rect(hwnd)
        .map(|rect| rect.height())
        .unwrap_or(760)
        .min(screen.rect.height());
    let x = screen.rect.left + (screen.rect.width() - width) / 2;
    let y = screen.rect.top + (screen.rect.height() - height) / 2;
    unsafe {
        if IsIconic(hwnd) != 0 {
            ShowWindow(hwnd, 9);
        }
        if SetWindowPos(hwnd, 0, x, y, width, height, 0x0004 | 0x0010) == 0 {
            return Err(io::Error::last_os_error());
        }
        SetForegroundWindow(hwnd);
    }
    Ok(())
}

fn hwnd_rect(hwnd: usize) -> Option<Rect> {
    let mut rect: RawRect = unsafe { mem::zeroed() };
    if unsafe { IsWindowVisible(hwnd) != 0 && GetWindowRect(hwnd, &mut rect) != 0 } {
        Some(raw_to_rect(rect))
    } else {
        None
    }
}

pub fn notify_existing() -> io::Result<()> {
    let hwnd = ACTIVATION_WINDOW.load(Ordering::SeqCst);
    if hwnd == 0 || unsafe { IsWindow(hwnd) } == 0 {
        return Err(io::Error::other("existing manager not found"));
    }
    if unsafe {
        super::ffi::SendMessageTimeoutW(
            hwnd,
            WM_ACTIVATE_MANAGER,
            0,
            0,
            0x0002,
            3000,
            std::ptr::null_mut(),
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

pub unsafe fn manager_hwnd() -> usize {
    FindWindowW(
        utf16("window-move · Window Move\0").as_ptr(),
        std::ptr::null(),
    )
}

pub fn is_foreground(hwnd: usize) -> bool {
    unsafe { GetForegroundWindow() == hwnd }
}

pub fn is_manager_window(hwnd: usize) -> bool {
    let title = unsafe { super::windows::window_title(hwnd) }.to_lowercase();
    title.starts_with("window move")
        || title.starts_with("window-move")
        || title.starts_with("window_move")
}

pub fn foreground_window_target() -> Option<crate::model::WindowTarget> {
    let hwnd = unsafe { GetForegroundWindow() };
    if hwnd == 0 || unsafe { IsWindow(hwnd) } == 0 {
        return None;
    }
    let mut pid = 0u32;
    unsafe { super::ffi::GetWindowThreadProcessId(hwnd, &mut pid) };
    Some(crate::model::WindowTarget { hwnd, pid })
}

pub fn foreground_window() -> usize {
    unsafe { GetForegroundWindow() }
}

pub fn is_valid_window(hwnd: usize) -> bool {
    hwnd != 0 && unsafe { IsWindow(hwnd) } != 0
}

pub fn set_foreground(hwnd: usize) {
    unsafe { SetForegroundWindow(hwnd) };
}
