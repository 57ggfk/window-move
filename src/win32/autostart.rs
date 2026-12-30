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
    set_enabled_at(hkey_current_user(), enabled)
}

fn set_enabled_at(root: *mut c_void, enabled: bool) -> io::Result<()> {
    let sub_key = utf16(RUN_KEY_WIDE);
    let value_name = utf16(VALUE_NAME);
    if !enabled {
        let status = unsafe { RegDeleteKeyValueW(root, sub_key.as_ptr(), value_name.as_ptr()) };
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
            root,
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
    is_enabled_at(hkey_current_user())
}

fn is_enabled_at(root: *mut c_void) -> bool {
    let sub_key = utf16(RUN_KEY_WIDE);
    let value_name = utf16(VALUE_NAME);
    let mut key = std::ptr::null_mut();
    if unsafe { RegOpenKeyExW(root, sub_key.as_ptr(), 0, KEY_QUERY_VALUE, &mut key) }
        != ERROR_SUCCESS
    {
        return false;
    }
    let mut kind = 0u32;
    // Only the value type is needed. A fixed data buffer can return ERROR_MORE_DATA.
    let mut size = 0;
    let found = unsafe {
        RegQueryValueExW(
            key,
            value_name.as_ptr(),
            std::ptr::null_mut(),
            &mut kind,
            std::ptr::null_mut(),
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
    fn autostart_round_trips_the_registry() {
        #[link(name = "advapi32")]
        extern "system" {
            fn RegLoadAppKeyW(
                path: *const u16,
                key: *mut *mut c_void,
                access: u32,
                flags: u32,
                reserved: u32,
            ) -> i32;
        }
        const KEY_ALL_ACCESS: u32 = 0xF003F;
        const REG_PROCESS_APPKEY: u32 = 1;
        let id = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path =
            std::env::temp_dir().join(format!("window-move-run-{}-{id}.hiv", std::process::id()));
        let name = utf16(&path.to_string_lossy());
        let mut root = std::ptr::null_mut();
        assert_eq!(
            unsafe {
                RegLoadAppKeyW(
                    name.as_ptr(),
                    &mut root,
                    KEY_ALL_ACCESS,
                    REG_PROCESS_APPKEY,
                    0,
                )
            },
            ERROR_SUCCESS
        );
        assert!(!is_enabled_at(root));
        set_enabled_at(root, true).unwrap();
        assert!(is_enabled_at(root));
        let command = utf16(&command_for(&format!(
            r"C:\{}window-move.exe",
            r"软件目录\".repeat(48)
        )));
        assert_eq!(
            unsafe {
                RegSetKeyValueW(
                    root,
                    utf16(RUN_KEY_WIDE).as_ptr(),
                    utf16(VALUE_NAME).as_ptr(),
                    REG_SZ,
                    command.as_ptr().cast(),
                    std::mem::size_of_val(command.as_slice()) as u32,
                )
            },
            ERROR_SUCCESS
        );
        assert!(
            is_enabled_at(root),
            "a long quoted Run value must still be detected"
        );
        set_enabled_at(root, false).unwrap();
        assert!(!is_enabled_at(root));
        set_enabled_at(root, false).unwrap();
        assert!(!is_enabled_at(root));
        unsafe { RegCloseKey(root) };
        let _ = std::fs::remove_file(path);
    }
}
