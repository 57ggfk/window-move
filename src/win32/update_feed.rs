use super::ffi::{
    HttpQueryInfoW, InternetCloseHandle, InternetOpenUrlW, InternetOpenW, InternetReadFile,
    InternetSetOptionW,
};
use std::ffi::c_void;
use std::io;

const INTERNET_OPEN_TYPE_PRECONFIG: u32 = 0;
const INTERNET_FLAG_SECURE: u32 = 0x0080_0000;
const INTERNET_FLAG_NO_UI: u32 = 0x0000_0200;
const INTERNET_FLAG_RELOAD: u32 = 0x8000_0000;
const INTERNET_OPTION_CONNECT_TIMEOUT: u32 = 2;
const INTERNET_OPTION_SEND_TIMEOUT: u32 = 5;
const INTERNET_OPTION_RECEIVE_TIMEOUT: u32 = 6;
const CONNECT_TIMEOUT_MS: u32 = 2000;
const SEND_TIMEOUT_MS: u32 = 2000;
const RECEIVE_TIMEOUT_MS: u32 = 3000;
const HTTP_QUERY_STATUS_CODE: u32 = 19;
const HTTP_QUERY_FLAG_NUMBER: u32 = 0x2000_0000;
const MAX_BODY_BYTES: usize = 16 * 1024;

fn utf16(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

struct InternetHandle(*mut c_void);

impl InternetHandle {
    fn is_null(&self) -> bool {
        self.0.is_null()
    }
}

impl Drop for InternetHandle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { InternetCloseHandle(self.0) };
        }
    }
}

pub fn fetch_latest_tag() -> io::Result<Option<String>> {
    let agent = utf16("window-move");
    let session = InternetHandle(unsafe {
        InternetOpenW(
            agent.as_ptr(),
            INTERNET_OPEN_TYPE_PRECONFIG,
            std::ptr::null(),
            std::ptr::null(),
            0,
        )
    });
    if session.is_null() {
        return Err(io::Error::last_os_error());
    }
    for (option, timeout) in [
        (INTERNET_OPTION_CONNECT_TIMEOUT, CONNECT_TIMEOUT_MS),
        (INTERNET_OPTION_SEND_TIMEOUT, SEND_TIMEOUT_MS),
        (INTERNET_OPTION_RECEIVE_TIMEOUT, RECEIVE_TIMEOUT_MS),
    ] {
        let mut value = timeout;
        let configured = unsafe {
            InternetSetOptionW(
                session.0,
                option,
                &mut value as *mut u32 as *mut c_void,
                std::mem::size_of::<u32>() as u32,
            )
        };
        if configured == 0 {
            return Err(io::Error::last_os_error());
        }
    }
    let url = utf16(crate::update_check::RELEASES_URL);
    let request = InternetHandle(unsafe {
        InternetOpenUrlW(
            session.0,
            url.as_ptr(),
            std::ptr::null(),
            0,
            INTERNET_FLAG_SECURE | INTERNET_FLAG_RELOAD | INTERNET_FLAG_NO_UI,
            0,
        )
    });
    if request.is_null() {
        return Err(io::Error::last_os_error());
    }
    let mut status = 0u32;
    let mut status_size = std::mem::size_of::<u32>() as u32;
    let queried = unsafe {
        HttpQueryInfoW(
            request.0,
            HTTP_QUERY_STATUS_CODE | HTTP_QUERY_FLAG_NUMBER,
            &mut status as *mut u32 as *mut c_void,
            &mut status_size,
            std::ptr::null_mut(),
        )
    };
    if queried == 0 {
        return Err(io::Error::last_os_error());
    }
    if status == 404 {
        return Ok(None);
    }
    if status != 200 {
        return Err(io::Error::other(format!("HTTP {status}")));
    }
    let mut body: Vec<u8> = Vec::with_capacity(MAX_BODY_BYTES);
    let mut buffer = [0u8; 4096];
    loop {
        if body.len() >= MAX_BODY_BYTES {
            break;
        }
        let mut read = 0u32;
        let fetched = unsafe {
            InternetReadFile(
                request.0,
                buffer.as_mut_ptr(),
                buffer.len() as u32,
                &mut read,
            )
        };
        if fetched == 0 {
            return Err(io::Error::last_os_error());
        }
        if read == 0 {
            break;
        }
        body.extend_from_slice(&buffer[..read as usize]);
    }
    Ok(crate::update_check::parse_tag_name(&String::from_utf8_lossy(&body)).map(str::to_string))
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    #[test]
    #[ignore = "performs a real network request"]
    fn fetch_latest_tag_fails_fast_or_returns_a_release() {
        let start = Instant::now();
        let result = crate::win32::fetch_latest_tag();
        let elapsed = start.elapsed();
        assert!(elapsed < Duration::from_secs(30), "took {elapsed:?}");
        match result {
            Ok(Some(tag)) => println!("latest release tag: {tag}"),
            Ok(None) => println!("no release published yet"),
            Err(error) => println!("network failed fast: {error}"),
        }
    }
}
