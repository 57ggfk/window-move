use super::ffi::{
    raw_to_rect, CreateMutexW, CreateWindowExW, DefSubclassProc, DefWindowProcW, DestroyWindow,
    FindWindowExW, GetForegroundWindow, GetModuleHandleW, GetWindowRect, IsIconic, IsWindow,
    IsWindowVisible, RawRect, RegisterClassW, RegisterHotKey, SetForegroundWindow, SetWindowPos,
    SetWindowSubclass, ShowWindow, UnregisterHotKey, WndClassW, ERROR_ALREADY_EXISTS,
    ERROR_HOTKEY_ALREADY_EXISTS, HWND_MESSAGE, WM_HOTKEY,
};
use super::screens::{cursor_position, enumerate_screens};
use crate::global_hotkey::{HotKey, HotKeyEvent};
use crate::i18n::errors;
use crate::model::Rect;
use std::ffi::c_void;
use std::io;
use std::mem;
use std::sync::{LazyLock, Mutex};

fn utf16(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

const WM_USER: u32 = 0x0400;
const WM_ACTIVATE_MANAGER: u32 = WM_USER + 1;
const WM_SETTINGCHANGE: u32 = 0x001A;
const WM_CLOSE: u32 = 0x0010;
const MANAGER_CLOSE_SUBCLASS_ID: usize = 0x574D43;
// The message-only window and iced updates run on the same UI thread.
thread_local! {
    static HOTKEY_GENERATION: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

const HOTKEY_CLASS: &str = "WindowMoveHotkey";
static HOTKEY_EVENTS: LazyLock<super::NativeEvents<HotKeyEvent>> =
    LazyLock::new(super::NativeEvents::new);
static CLOSE_REQUESTS: LazyLock<super::NativeEvents<()>> = LazyLock::new(super::NativeEvents::new);

pub fn close_request_subscription() -> iced::Subscription<()> {
    iced::Subscription::run(|| CLOSE_REQUESTS.stream())
}

pub(super) fn post_close_request() {
    CLOSE_REQUESTS.send(());
}

// iced's CloseRequested subscription may not be installed when WM_CLOSE arrives
// during startup or a subscription rebuild. Observe the real HWND synchronously
// instead, letting the app decide between hiding to the tray and exiting.
unsafe extern "system" fn manager_close_proc(
    hwnd: usize,
    message: u32,
    wparam: usize,
    lparam: isize,
    _id: usize,
    _reference: usize,
) -> isize {
    if message == WM_CLOSE {
        post_close_request();
        return 0;
    }
    DefSubclassProc(hwnd, message, wparam, lparam)
}

pub fn observe_manager_close(hwnd: usize) {
    if hwnd == 0 {
        return;
    }
    unsafe {
        let _ = SetWindowSubclass(hwnd, Some(manager_close_proc), MANAGER_CLOSE_SUBCLASS_ID, 0);
    }
}

pub fn hotkey_subscription() -> iced::Subscription<HotKeyEvent> {
    iced::Subscription::run(|| HOTKEY_EVENTS.stream())
}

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
        if io::Error::last_os_error().raw_os_error() == Some(ERROR_ALREADY_EXISTS as i32) {
            unsafe { super::ffi::CloseHandle(handle) };
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "another instance is running",
            ));
        }
        Ok(Self { handle })
    }
}

impl Drop for Singleton {
    fn drop(&mut self) {
        unsafe {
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
        WM_HOTKEY => {
            HOTKEY_EVENTS.send(HotKeyEvent::Pressed {
                id: wparam as i32,
                generation: HOTKEY_GENERATION.get(),
                foreground: foreground_window_target(),
                cursor: cursor_position().ok(),
            });
            0
        }
        WM_ACTIVATE_MANAGER => {
            HOTKEY_EVENTS.send(HotKeyEvent::Show);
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

fn create_hotkey_window() -> io::Result<usize> {
    let instance = unsafe { GetModuleHandleW(std::ptr::null()) };
    let class_name = utf16(HOTKEY_CLASS);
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
    Ok(hwnd)
}

impl GlobalHotKey {
    pub fn new() -> io::Result<Self> {
        let singleton = match Singleton::acquire() {
            Ok(guard) => Some(guard),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                return Ok(Self {
                    singleton: None,
                    hwnd: 0,
                });
            }
            Err(error) => return Err(error),
        };
        let hwnd = create_hotkey_window()?;
        Ok(Self { singleton, hwnd })
    }

    #[cfg(test)]
    pub fn isolated() -> io::Result<Self> {
        Ok(Self {
            singleton: None,
            hwnd: create_hotkey_window()?,
        })
    }

    pub fn is_primary(&self) -> bool {
        self.singleton.is_some()
    }

    pub fn hwnd(&self) -> usize {
        self.hwnd
    }
}

impl Drop for GlobalHotKey {
    fn drop(&mut self) {
        if self.hwnd != 0 {
            unsafe { DestroyWindow(self.hwnd) };
        }
    }
}

#[derive(Default)]
pub struct Bindings {
    hwnd: usize,
    pub toggle: Option<HotKey>,
    pub move_foreground: Option<HotKey>,
    pub hide_foreground: Option<HotKey>,
}

impl Bindings {
    pub fn new(hwnd: usize) -> Self {
        Self {
            hwnd,
            ..Self::default()
        }
    }

    pub fn keys(&self) -> [Option<HotKey>; 3] {
        [self.toggle, self.move_foreground, self.hide_foreground]
    }

    pub fn generation(&self) -> u64 {
        HOTKEY_GENERATION.get()
    }

    pub fn start_recording(&self) {
        HOTKEY_GENERATION.set(self.generation().wrapping_add(1));
    }

    pub fn finish_recording(&self) {
        use windows::Win32::{
            Foundation::HWND,
            UI::WindowsAndMessaging::{PeekMessageW, PostQuitMessage, MSG, PM_REMOVE, WM_QUIT},
        };
        // Retire messages already forwarded to iced and discard only pending
        // WM_HOTKEYs for this HWND. A separate activation request survives.
        HOTKEY_GENERATION.set(self.generation().wrapping_add(1));
        if self.hwnd != 0 {
            let mut msg = MSG::default();
            let window = HWND(self.hwnd as _);
            unsafe {
                while PeekMessageW(&mut msg, Some(window), WM_HOTKEY, WM_HOTKEY, PM_REMOVE)
                    .as_bool()
                {
                    // WM_QUIT is returned even when outside the filter range.
                    if msg.message == WM_QUIT {
                        PostQuitMessage(msg.wParam.0 as i32);
                        break;
                    }
                }
            }
        }
    }

    // Keep all old registrations until both registration and persistence succeed.
    // Reuse a chord when restoring defaults swaps the actions.
    pub fn replace(
        &mut self,
        toggle: Option<HotKey>,
        move_foreground: Option<HotKey>,
        hide_foreground: Option<HotKey>,
        save: impl FnOnce() -> io::Result<()>,
    ) -> io::Result<()> {
        if self.hwnd == 0 || unsafe { IsWindow(self.hwnd) } == 0 {
            return Err(io::Error::other(errors::HOTKEY_WINDOW));
        }
        let new = [toggle, move_foreground, hide_foreground];
        for (index, key) in new.iter().enumerate() {
            if key.is_some() && new[..index].contains(key) {
                return Err(io::Error::from_raw_os_error(
                    ERROR_HOTKEY_ALREADY_EXISTS as i32,
                ));
            }
        }
        let old = self.keys();
        let mut staged = Vec::new();
        let result = new
            .into_iter()
            .flatten()
            .filter(|key| !old.contains(&Some(*key)))
            .try_for_each(|key| {
                if unsafe {
                    RegisterHotKey(
                        self.hwnd,
                        key.registration_id(),
                        key.flags(),
                        u32::from(key.key),
                    )
                } == 0
                {
                    return Err(io::Error::last_os_error());
                }
                staged.push(key);
                Ok(())
            })
            .and_then(|()| save());
        if let Err(error) = result {
            for key in staged {
                unsafe { UnregisterHotKey(self.hwnd, key.registration_id()) };
            }
            return Err(error);
        }
        for key in old
            .into_iter()
            .flatten()
            .filter(|key| !new.contains(&Some(*key)))
        {
            unsafe { UnregisterHotKey(self.hwnd, key.registration_id()) };
        }
        self.toggle = toggle;
        self.move_foreground = move_foreground;
        self.hide_foreground = hide_foreground;
        Ok(())
    }
}

impl Drop for Bindings {
    fn drop(&mut self) {
        for key in [self.toggle, self.move_foreground, self.hide_foreground]
            .into_iter()
            .flatten()
        {
            unsafe { UnregisterHotKey(self.hwnd, key.registration_id()) };
        }
    }
}

pub fn set_manager_visible(hwnd: usize, visible: bool) -> bool {
    if super::windows::window_pid(hwnd) != Some(std::process::id()) {
        return false;
    }
    const SW_HIDE: i32 = 0;
    const SW_SHOW: i32 = 5;
    unsafe {
        ShowWindow(hwnd, if visible { SW_SHOW } else { SW_HIDE });
        (IsWindowVisible(hwnd) != 0) == visible
    }
}

pub fn minimize_manager(hwnd: usize) -> io::Result<()> {
    if super::windows::window_pid(hwnd) != Some(std::process::id()) {
        return Err(io::Error::other(errors::MANAGER_MISSING));
    }
    // Finish the state change before another queued toggle observes the HWND.
    unsafe { ShowWindow(hwnd, 6) };
    if unsafe { IsIconic(hwnd) } == 0 {
        return Err(io::Error::other(errors::MINIMIZE_FAILED));
    }
    Ok(())
}

pub fn recall_with_window(hwnd: usize) -> io::Result<()> {
    if super::windows::window_pid(hwnd) != Some(std::process::id()) {
        return Err(io::Error::other(errors::MANAGER_MISSING));
    }
    // A minimized GetWindowRect reports the shell's icon size.
    if unsafe { IsIconic(hwnd) } != 0 {
        unsafe { ShowWindow(hwnd, 9) };
    }
    let point = cursor_position().ok();
    let screens = enumerate_screens()?;
    let screen = screens
        .iter()
        .find(|screen| point.is_some_and(|(x, y)| screen.rect.contains(x, y)))
        .or_else(|| screens.iter().find(|screen| screen.primary))
        .or_else(|| screens.first())
        .ok_or_else(|| io::Error::other(errors::NO_DISPLAY))?;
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
        if SetWindowPos(hwnd, 0, x, y, width, height, 0x0004 | 0x0010) == 0 {
            return Err(io::Error::last_os_error());
        }
        if SetForegroundWindow(hwnd) == 0 && !is_foreground(hwnd) {
            return Err(io::Error::other(errors::FOCUS_DENIED));
        }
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
    // A message-only window is not returned by FindWindowW. Only the
    // mutex owner creates this window, so a second process cannot notify itself.
    let hwnd = unsafe {
        FindWindowExW(
            HWND_MESSAGE,
            0,
            utf16(HOTKEY_CLASS).as_ptr(),
            std::ptr::null(),
        )
    };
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

pub fn is_foreground(hwnd: usize) -> bool {
    hwnd != 0 && unsafe { IsIconic(hwnd) == 0 && GetForegroundWindow() == hwnd }
}

pub fn foreground_window_target() -> Option<crate::model::WindowTarget> {
    let hwnd = unsafe { GetForegroundWindow() };
    if !is_foreground(hwnd) || unsafe { IsWindowVisible(hwnd) == 0 } {
        return None;
    }
    let pid = super::windows::window_pid(hwnd)?;
    Some(crate::model::WindowTarget { hwnd, pid })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcut_burst_delivers_each_command_once() {
        use iced::futures::{FutureExt, StreamExt};
        for id in 1..=12 {
            unsafe { hotkey_proc(0, WM_HOTKEY, id, 0) };
        }
        let mut stream = HOTKEY_EVENTS.stream();
        for expected in 1..=12 {
            assert!(
                matches!(stream.next().now_or_never().flatten(), Some(HotKeyEvent::Pressed { id, .. }) if id == expected)
            );
        }
        assert!(stream.next().now_or_never().is_none());
    }

    #[test]
    #[ignore = "requires a private Windows desktop"]
    fn shortcut_native_recording_preserves_win_binding_and_retires_queued_presses() {
        use super::super::ffi::{PostMessageW, SendMessageW};
        use iced::futures::{FutureExt, StreamExt};
        use windows::Win32::{
            Foundation::HWND,
            UI::WindowsAndMessaging::{PeekMessageW, MSG, PM_REMOVE},
        };
        let primary = GlobalHotKey::new().unwrap();
        assert!(primary.is_primary());
        let hwnd = primary.hwnd();
        let mut bindings = Bindings::new(hwnd);
        let win = HotKey::parse("ctrl+shift+win+f8").unwrap();
        bindings.replace(Some(win), None, None, || Ok(())).unwrap();
        let mut stream = HOTKEY_EVENTS.stream();
        bindings.start_recording();
        let generation = bindings.generation();
        let id = win.registration_id() as usize;
        unsafe {
            SendMessageW(hwnd, WM_HOTKEY, id, 0);
            assert_ne!(PostMessageW(hwnd, WM_HOTKEY, id, 0), 0);
            assert_ne!(PostMessageW(hwnd, WM_ACTIVATE_MANAGER, 0, 0), 0);
        }
        bindings.finish_recording();
        assert_ne!(bindings.generation(), generation);
        assert!(
            matches!(stream.next().now_or_never().flatten(), Some(HotKeyEvent::Pressed { id: chord, generation: stamp, .. }) if chord == win.registration_id() && stamp == generation)
        );
        let mut msg = MSG::default();
        let window = HWND(hwnd as _);
        unsafe {
            assert!(
                !PeekMessageW(&mut msg, Some(window), WM_HOTKEY, WM_HOTKEY, PM_REMOVE).as_bool()
            );
            assert!(PeekMessageW(
                &mut msg,
                Some(window),
                WM_ACTIVATE_MANAGER,
                WM_ACTIVATE_MANAGER,
                PM_REMOVE
            )
            .as_bool());
            assert_eq!(RegisterHotKey(0, 55, win.flags(), u32::from(win.key)), 0);
        }
    }

    #[test]
    #[ignore = "requires a private Windows desktop"]
    fn shortcut_native_conflict_keeps_the_previous_binding() {
        let primary = GlobalHotKey::new().unwrap();
        assert!(primary.is_primary());
        let old = HotKey::parse("ctrl+alt+space").unwrap();
        let occupied = HotKey::parse("ctrl+alt+m").unwrap();
        let mut bindings = Bindings::new(primary.hwnd());
        let old_key = u32::from(old.key);
        bindings
            .replace(Some(old), Some(occupied), None, || Ok(()))
            .unwrap();
        let probe = || unsafe { RegisterHotKey(0, 55, old.flags(), old_key) };
        assert_eq!(probe(), 0, "missing initial registration");
        assert!(bindings
            .replace(Some(occupied), Some(occupied), None, || Ok(()))
            .is_err());
        assert_eq!(probe(), 0, "lost old binding on conflict");
        let new = HotKey::parse("ctrl+alt+j").unwrap();
        assert_ne!(
            unsafe { RegisterHotKey(0, 56, new.flags(), u32::from(new.key)) },
            0
        );
        assert!(bindings
            .replace(Some(new), Some(occupied), None, || Ok(()))
            .is_err());
        assert_eq!(probe(), 0, "lost old binding on external conflict");
        unsafe { UnregisterHotKey(0, 56) };
        assert!(bindings
            .replace(Some(new), Some(occupied), None, || Err(io::Error::other(
                "save"
            )))
            .is_err());
        assert_eq!(probe(), 0, "lost old binding after save failed");
        bindings
            .replace(Some(new), Some(occupied), None, || Ok(()))
            .unwrap();
        assert_ne!(probe(), 0, "old binding was not released");
        unsafe { UnregisterHotKey(0, 55) };
        bindings
            .replace(Some(occupied), Some(new), None, || Ok(()))
            .unwrap();
        bindings.replace(None, None, None, || Ok(())).unwrap();
        assert_ne!(
            unsafe { RegisterHotKey(0, 56, new.flags(), u32::from(new.key)) },
            0
        );
        unsafe { UnregisterHotKey(0, 56) };
    }
}
