use super::ffi::{
    raw_to_rect, EnumDisplayMonitors, GetCursorPos, GetDpiForMonitor, GetMonitorInfoW, MonitorInfo,
    RawPoint, RawRect, HDC, HMONITOR,
};
use crate::model::Screen;
use std::mem;

pub fn cursor_position() -> std::io::Result<(i32, i32)> {
    let mut point = RawPoint { x: 0, y: 0 };
    if unsafe { GetCursorPos(&mut point) } == 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok((point.x, point.y))
}

const MONITORINFOF_PRIMARY: u32 = 1;

unsafe extern "system" fn monitor_cb(
    monitor: HMONITOR,
    _dc: HDC,
    _rect: *mut RawRect,
    data: isize,
) -> i32 {
    let screens = &mut *(data as *mut Vec<Screen>);
    let mut info: MonitorInfo = mem::zeroed();
    info.cb_size = mem::size_of::<MonitorInfo>() as u32;
    if GetMonitorInfoW(monitor, &mut info) != 0 {
        let mut dx = 96;
        let mut dy = 96;
        let dpi = if GetDpiForMonitor(monitor, 0, &mut dx, &mut dy) == 0 {
            dx
        } else {
            96
        };
        screens.push(Screen {
            monitor: monitor as usize,
            rect: raw_to_rect(info.monitor_rect),
            work_rect: Some(raw_to_rect(info.work_rect)),
            primary: info.flags & MONITORINFOF_PRIMARY != 0,
            dpi,
        });
    }
    1
}

pub fn enumerate_screens() -> std::io::Result<Vec<Screen>> {
    let mut screens: Vec<Screen> = Vec::new();
    unsafe {
        if EnumDisplayMonitors(
            std::ptr::null_mut(),
            std::ptr::null(),
            Some(monitor_cb),
            &mut screens as *mut _ as isize,
        ) == 0
        {
            return Err(std::io::Error::last_os_error());
        }
    }
    Ok(screens)
}
