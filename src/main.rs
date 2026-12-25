#![cfg_attr(not(test), windows_subsystem = "windows")]

mod app;
mod cli;
mod layout;
mod model;
mod search;
mod win32;

fn main() -> iced::Result {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if cli::dispatch(&args) {
        return Ok(());
    }
    app::run(args)
}
