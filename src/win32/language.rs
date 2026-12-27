use super::ffi::GetUserDefaultUILanguage;

pub fn user_default_ui_language() -> u16 {
    unsafe { GetUserDefaultUILanguage() }
}
