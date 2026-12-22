use std::ffi::OsString;
use std::os::raw::{c_int, c_void};
use std::os::windows::ffi::OsStringExt;
use std::ptr;

type HWND = *mut c_void;
type HMONITOR = *mut c_void;

#[link(name = "user32")]
extern "system" {
    fn EnumWindows(enum_proc: Option<unsafe extern "system" fn(HWND, is_param: isize) -> bool>, lparam: isize) -> bool;
    fn GetWindowTextW(hwnd: HWND, buf: *mut u16, max: c_int) -> c_int;
    fn GetWindowRect(hwnd: HWND, rect: *mut RECT) -> bool;
    fn MonitorFromWindow(hwnd: HWND, flags: u32) -> HMONITOR;
    fn GetMonitorInfoW(hmonitor: HMONITOR, info: *mut MONITORINFO) -> bool;
    fn SetWindowPos(hwnd: HWND, hWndInsertAfter: HWND, x: c_int, y: c_int, cx: c_int, cy: c_int, flags: u32) -> bool;
    fn GetSystemMetrics(index: c_int) -> c_int;
}

#[derive(Clone, Copy)]
#[repr(C)]
struct RECT { left: c_int, top: c_int, right: c_int, bottom: c_int }
#[repr(C)]
struct MONITORINFO { cb_size: u32, monitor_rect: RECT, work_rect: RECT, flags: u32 }

const SM_CMONITORS: c_int = 80;
const SWP_NOSIZE: u32 = 0x0001;
const SWP_NOZORDER: u32 = 0x0004;
const SWP_NOACTIVATE: u32 = 0x0010;

unsafe fn window_title(hwnd: HWND) -> String {
    let mut buf = vec![0u16; 512];
    let n = GetWindowTextW(hwnd, buf.as_mut_ptr(), 512);
    if n <= 0 { return String::new(); }
    OsString::from_wide(&buf[..n as usize]).to_string_lossy().into_owned()
}

struct WinInfo { hwnd: HWND, title: String, monitor: usize }

unsafe extern "system" fn collect_cb(hwnd: HWND, lparam: isize) -> bool {
    let wins: &mut Vec<WinInfo> = &mut *(lparam as *mut Vec<WinInfo>);
    
    let title = window_title(hwnd);
    
    let mut rect = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    if !GetWindowRect(hwnd, &mut rect) { return true; }
    
    let hmon = MonitorFromWindow(hwnd, 2);
    let mut mi = MONITORINFO { cb_size: std::mem::size_of::<MONITORINFO>() as u32, monitor_rect: rect, work_rect: rect, flags: 0 };
    let mut idx = 0usize;
    if GetMonitorInfoW(hmon, &mut mi) {
        idx = mi.monitor_rect.left.max(0) as usize;
    }
    wins.push(WinInfo { hwnd, title, monitor: idx });
    true
}

fn list_windows() -> Vec<WinInfo> {
    unsafe {
        let mut wins = Vec::new();
        EnumWindows(Some(collect_cb), &mut wins as *mut Vec<WinInfo> as isize);
        wins
    }
}

fn monitor_count() -> usize {
    unsafe { GetSystemMetrics(SM_CMONITORS) as usize }
}

fn move_window(hwnd: HWND, x: c_int, y: c_int) {
    unsafe {
        SetWindowPos(hwnd, ptr::null_mut(), x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(|s| s.as_str()) {
        Some("list") => {
            println!("monitors: {}", monitor_count());
            for w in list_windows() {
                println!("{}\t{}\t{:p}", w.monitor, w.title, w.hwnd);
            }
        }
        Some("move") => {
            if args.len() < 4 { eprintln!("usage: move <hwnd-hex> <x> <y>"); std::process::exit(2); }
            let hwnd = usize::from_str_radix(args[1].trim_start_matches("0x"), 16).expect("bad hwnd");
            let x: c_int = args[2].parse().expect("bad x");
            let y: c_int = args[3].parse().expect("bad y");
            move_window(hwnd as HWND, x, y);
            println!("moved");
        }
        _ => {
            eprintln!("window-move: a quick window mover for Windows 10/11");
            eprintln!("usage:");
            eprintln!("  window-move list               list visible windows and their monitors");
            eprintln!("  window-move move <hwnd-hex> <x> <y>   move a window to a position");
        }
    }
}






