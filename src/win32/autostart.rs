use super::ffi::{
    RegCloseKey, RegDeleteKeyValueW, RegOpenKeyExW, RegQueryValueExW, RegSetKeyValueW,
};
use std::ffi::c_void;
use std::io;

const RUN_KEY_WIDE: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const VALUE_NAME: &str = "WindowMove";
const REG_SZ: u32 = 1;
const ERROR_SUCCESS: i32 = 0;
const ERROR_FILE_NOT_FOUND: i32 = 2;
const KEY_QUERY_VALUE: u32 = 0x0001;

fn utf16(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn hkey_current_user() -> *mut c_void {
    (0x80000001usize) as *mut c_void
}

pub(super) fn command_for(exe_path: &str) -> String {
    format!("\"{exe_path}\"")
}

pub fn set_enabled(enabled: bool) -> io::Result<()> {
    let sub_key = utf16(RUN_KEY_WIDE);
    let value_name = utf16(VALUE_NAME);
    if !enabled {
        let status = unsafe {
            RegDeleteKeyValueW(hkey_current_user(), sub_key.as_ptr(), value_name.as_ptr())
        };
        if status == ERROR_SUCCESS || status == ERROR_FILE_NOT_FOUND {
            return Ok(());
        }
        return Err(io::Error::from_raw_os_error(status));
    }
    let exe = std::env::current_exe()?;
    let command = command_for(&exe.display().to_string());
    let data = utf16(&command);
    let status = unsafe {
        RegSetKeyValueW(
            hkey_current_user(),
            sub_key.as_ptr(),
            value_name.as_ptr(),
            REG_SZ,
            data.as_ptr() as *const c_void,
            (data.len() * std::mem::size_of::<u16>()) as u32,
        )
    };
    if status == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(status))
    }
}

pub fn is_enabled() -> bool {
    let sub_key = utf16(RUN_KEY_WIDE);
    let value_name = utf16(VALUE_NAME);
    let mut key = std::ptr::null_mut();
    if unsafe {
        RegOpenKeyExW(
            hkey_current_user(),
            sub_key.as_ptr(),
            0,
            KEY_QUERY_VALUE,
            &mut key,
        )
    } != ERROR_SUCCESS
    {
        return false;
    }
    let mut kind = 0u32;
    let mut buffer = [0u8; 512];
    let mut size = buffer.len() as u32;
    let found = unsafe {
        RegQueryValueExW(
            key,
            value_name.as_ptr(),
            std::ptr::null_mut(),
            &mut kind,
            buffer.as_mut_ptr(),
            &mut size,
        )
    };
    unsafe { RegCloseKey(key) };
    found == ERROR_SUCCESS && kind == REG_SZ
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_quotes_paths_with_spaces() {
        assert_eq!(
            command_for(r"C:\Program Files\Window Move\window-move.exe"),
            r#""C:\Program Files\Window Move\window-move.exe""#
        );
        assert_eq!(
            command_for(r"C:\wm\window-move.exe"),
            r#""C:\wm\window-move.exe""#
        );
    }

    #[test]
    #[ignore = "writes and removes the real HKCU Run value"]
    fn autostart_round_trips_the_registry() {
        assert!(set_enabled(true).is_ok());
        assert!(is_enabled());
        assert!(set_enabled(false).is_ok());
        assert!(!is_enabled());
        assert!(set_enabled(false).is_ok());
        assert!(!is_enabled());
    }
}
