use crate::model::{WindowAction, WindowPlacement, LIST_PREVIEW_WIDTH};
use crate::win32::{
    self, apply_window_action, enumerate_screens, enumerate_windows, move_window,
    move_window_to_screen,
};

pub(crate) fn dispatch(args: &[String]) -> bool {
    let handler: fn(&[String]) = match args.first().map(String::as_str) {
        Some("list") => |_| list(),
        Some("move") => move_to_position,
        Some("--move-to-screen") => move_to_screen,
        Some("--window-action") => window_action,
        Some("thumbs") => |_| thumbs(),
        _ => return false,
    };
    win32::attach_parent_console();
    handler(args);
    true
}

fn list() {
    match enumerate_screens() {
        Ok(screens) => {
            println!("screens: {}", screens.len());
            for (i, s) in screens.iter().enumerate() {
                let (w, h) = s.resolution();
                println!(
                    "screen {} {}x{} {}%{}",
                    i + 1,
                    w,
                    h,
                    s.scale_percent(),
                    if s.primary { " primary" } else { "" }
                );
            }
            let windows = enumerate_windows(0, &screens);
            println!("windows: {}", windows.len());
            for w in windows {
                println!(
                    "{:#x}\t{}\t{}\t屏幕 {}\t{}x{}\t{}",
                    w.hwnd,
                    w.program,
                    w.title,
                    w.screen + 1,
                    w.rect.width(),
                    w.rect.height(),
                    w.state.as_str()
                );
            }
        }
        Err(error) => {
            eprintln!("list failed: {error}");
            std::process::exit(1);
        }
    }
}

fn move_to_position(args: &[String]) {
    if args.len() < 4 {
        eprintln!("usage: move <hwnd-hex> <x> <y>");
        std::process::exit(2);
    }
    let hwnd = usize::from_str_radix(args[1].trim_start_matches("0x"), 16).expect("bad hwnd");
    let x: i32 = args[2].parse().expect("bad x");
    let y: i32 = args[3].parse().expect("bad y");
    match move_window(hwnd, x, y) {
        Ok(WindowPlacement { rect, .. }) => println!(
            "moved to {},{} size {}x{}",
            rect.left,
            rect.top,
            rect.width(),
            rect.height()
        ),
        Err(error) => {
            eprintln!("move failed: {error}");
            std::process::exit(1);
        }
    }
}

fn move_to_screen(args: &[String]) {
    if args.len() < 3 {
        eprintln!("usage: --move-to-screen <hwnd-hex> <screen-index>");
        std::process::exit(2);
    }
    let hwnd = usize::from_str_radix(args[1].trim_start_matches("0x"), 16).expect("bad hwnd");
    let screen: usize = args[2].parse().expect("bad screen index");
    match enumerate_screens() {
        Ok(screens) => match move_window_to_screen(hwnd, screen, &screens) {
            Ok(rect) => println!(
                "moved to {},{} size {}x{}",
                rect.left,
                rect.top,
                rect.width(),
                rect.height()
            ),
            Err(error) => {
                eprintln!("move-to-screen failed: {error}");
                std::process::exit(1);
            }
        },
        Err(error) => {
            eprintln!("screen enumeration failed: {error}");
            std::process::exit(1);
        }
    }
}

fn window_action(args: &[String]) {
    if args.len() < 3 {
        eprintln!("usage: --window-action <hwnd-hex> <minimize|restore|maximize|toggle-topmost|close|activate>");
        std::process::exit(2);
    }
    let hwnd = usize::from_str_radix(args[1].trim_start_matches("0x"), 16).expect("bad hwnd");
    let action = match args[2].as_str() {
        "minimize" => WindowAction::Minimize,
        "restore" => WindowAction::Restore,
        "maximize" => WindowAction::Maximize,
        "toggle-topmost" => WindowAction::ToggleTopmost,
        "close" => WindowAction::Close,
        "activate" => WindowAction::Activate,
        _ => {
            eprintln!("unknown window action");
            std::process::exit(2);
        }
    };
    match apply_window_action(hwnd, action) {
        Ok(()) => println!("action done: {}", args[2]),
        Err(error) => {
            eprintln!("window-action failed: {error}");
            std::process::exit(1);
        }
    }
}

fn thumbs() {
    let settings = crate::settings::load();
    if settings.privacy_mode == crate::settings::PrivacyMode::Hidden {
        println!("Preview capture disabled");
        return;
    }
    let rules = crate::ignore::parse_rules(&settings.ignore_rules.join(";"));
    let screens = match enumerate_screens() {
        Ok(screens) => screens,
        Err(error) => {
            eprintln!("list failed: {error}");
            std::process::exit(1);
        }
    };
    let windows = win32::enumerate_windows_excluding(0, &screens, &rules);
    println!("windows: {}", windows.len());
    for w in windows {
        match win32::capture_window(
            &w,
            &rules,
            settings.privacy_mode,
            LIST_PREVIEW_WIDTH,
            settings.glass_blur,
            || true,
        ) {
            Some((cw, ch, pixels)) => {
                println!(
                    "{:#x}\t{}\t{}\t{}x{}\tcapture {}x{} nonblack {}/{}",
                    w.hwnd,
                    w.program,
                    w.title,
                    w.rect.width(),
                    w.rect.height(),
                    cw,
                    ch,
                    pixels
                        .chunks_exact(4)
                        .step_by(512)
                        .filter(|p| p[0] != 0 || p[1] != 0 || p[2] != 0)
                        .count()
                        * 512,
                    pixels.len() / 4
                );
            }
            None => {
                println!(
                    "{:#x}\t{}\t{}\t{}x{}\tcapture FAILED",
                    w.hwnd,
                    w.program,
                    w.title,
                    w.rect.width(),
                    w.rect.height()
                );
            }
        }
    }
}

#[test]
fn non_commands_are_left_to_the_gui() {
    assert!(!dispatch(&[]));
    for argument in ["gui", "layout", "unknown"] {
        assert!(!dispatch(&[argument.to_owned()]));
    }
}
