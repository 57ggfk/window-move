#![cfg_attr(not(test), windows_subsystem = "windows")]

mod app;
mod batch;
mod cli;
mod exclusion;
mod global_hotkey;
mod i18n;
mod layout;
mod model;
mod search;
mod settings;
mod templates;
mod theme;
mod update_check;
mod win32;

fn main() -> iced::Result {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if cli::dispatch(&args) {
        return Ok(());
    }
    let toggle = match win32::GlobalHotKey::new() {
        Ok(toggle) => toggle,
        Err(error) => {
            eprintln!("hotkey setup failed: {error}");
            return Ok(());
        }
    };
    if !toggle.is_primary() {
        let status = match win32::notify_existing() {
            Ok(()) => "已唤回已有 Window Move 实例".into(),
            Err(error) => format!("无法唤回已有实例: {error}"),
        };
        eprintln!("{status}");
        return Ok(());
    }
    if let Err(error) = win32::register_saved_hotkey(&toggle) {
        eprintln!("全局快捷键注册失败: {error}");
    }
    let settings = settings::load();
    let language = i18n::Language::resolve(settings.language, win32::user_default_ui_language());
    let tray = match win32::tray::Tray::create(language) {
        Ok(tray) => tray,
        Err(error) => {
            eprintln!("tray setup failed: {error}");
            win32::tray::Tray::detached()
        }
    };
    app::run(args, toggle, tray)
}
