use super::ffi::{RegCloseKey, RegOpenKeyExW, RegQueryValueExW};

fn utf16(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

pub fn system_uses_dark() -> bool {
    let sub_key = utf16("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize\0");
    let value_name = utf16("AppsUseLightTheme\0");
    let mut key = std::ptr::null_mut();
    if unsafe {
        RegOpenKeyExW(
            (0x80000001usize) as *mut _,
            sub_key.as_ptr(),
            0,
            0x0001,
            &mut key,
        )
    } != 0
    {
        return false;
    }
    let mut kind = 0u32;
    let mut value = 0u32;
    let mut size = std::mem::size_of::<u32>() as u32;
    let ok = unsafe {
        RegQueryValueExW(
            key,
            value_name.as_ptr(),
            std::ptr::null_mut(),
            &mut kind,
            &mut value as *mut u32 as *mut u8,
            &mut size,
        )
    };
    unsafe { RegCloseKey(key) };
    ok == 0 && kind == 4 && size == 4 && value == 0
}
