//! Windows 10/11 native core: screen and window enumeration, moving, actions.
//!
//! This is the platform layer shared by the iced GUI and the CLI. It is kept
//! dependency-free (hand-rolled `extern "system"`) so it can be unit-tested and
//! reused without pulling a GUI runtime into the CLI path. UIA bridging is the
//! exception and lives in `a11y`.

pub(crate) mod a11y;
mod actions;
mod autostart;
mod batch;
mod capture;
mod feedback;
mod ffi;
pub(crate) mod hidden;
mod hotkey_layout;
mod language;
mod manager_icon;
mod occlusion;
mod placement;
mod screens;
mod single_instance;
mod templates;
mod theme;
pub(crate) mod tray;
mod update_feed;
mod windows;

pub(crate) use autostart::{is_enabled as autostart_enabled, set_enabled as set_autostart_enabled};

pub(crate) use actions::{
    apply_window_action, manager_focused, move_window, move_window_to_screen, move_window_traced,
    move_window_with,
};
pub(crate) use batch::{execute_batch, BatchMove};
#[cfg(test)]
pub(crate) use capture::PRINTS;
pub(crate) use capture::{
    capture_allowed, capture_glass_grid, capture_window, may_capture, window_icon, GlassGrid,
    GlassParams, GLASS_BLUR_DEFAULT, GLASS_BLUR_MAX, GLASS_BLUR_MIN, ICON_SIZE,
};
pub(crate) use feedback::{activation_hint, double_click};
pub(crate) use hidden::{hide_window, restore_batch, restore_hidden};
pub(crate) use hotkey_layout::character_vk;
pub(crate) use language::user_default_ui_language;
pub(crate) use manager_icon::set_manager_icons;
#[cfg(test)]
pub(crate) use occlusion::add_chromium_fixture;
pub(crate) use occlusion::{overlaps_chromium, PreviewOcclusion};
pub(crate) use placement::{capture_position, move_minimized, restore_position, WindowPosition};
pub(crate) use screens::cursor_position;
pub(crate) use screens::enumerate_screens;
pub(crate) use single_instance::{
    close_request_subscription, hotkey_subscription, set_system_theme_sender,
};
pub(crate) use single_instance::{
    foreground_window_target, is_foreground, minimize_manager, notify_existing,
    observe_manager_close, recall_with_window, set_manager_visible, Bindings, GlobalHotKey,
};
pub(crate) use templates::apply_template;
pub(crate) use theme::system_uses_dark;
pub(crate) use tray::{set_language as set_tray_language, subscription as tray_subscription};
pub(crate) use update_feed::fetch_latest_tag;
#[cfg(test)]
pub(crate) use windows::is_resizable;
pub(crate) use windows::{
    arrange_size, enumerate_windows, enumerate_windows_excluding, is_current, is_managed,
    window_placement, window_z_order,
};

// Native windows can receive messages before iced starts polling. Keep the
// queue alive across UI updates and subscription restarts.
struct NativeEvents<T> {
    sender: iced::futures::channel::mpsc::UnboundedSender<T>,
    receiver: std::sync::Mutex<iced::futures::channel::mpsc::UnboundedReceiver<T>>,
}

impl<T> NativeEvents<T> {
    fn new() -> Self {
        let (sender, receiver) = iced::futures::channel::mpsc::unbounded();
        Self {
            sender,
            receiver: std::sync::Mutex::new(receiver),
        }
    }

    fn send(&self, event: T) {
        let _ = self.sender.unbounded_send(event);
    }

    fn stream(&'static self) -> impl iced::futures::Stream<Item = T> {
        use iced::futures::StreamExt;
        iced::futures::stream::poll_fn(move |cx| self.receiver.lock().unwrap().poll_next_unpin(cx))
    }
}

pub(crate) fn attach_parent_console() {
    const ATTACH_PARENT_PROCESS: u32 = u32::MAX;
    unsafe {
        ffi::AttachConsole(ATTACH_PARENT_PROCESS);
    }
}
