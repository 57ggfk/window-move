use super::ffi::{
    raw_to_rect, BitmapInfoHeader, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject,
    DestroyIcon, DrawIconEx, ExtractIconExW, GdiFlush, GetClassLongPtrW, GetStockObject,
    GetWindowRect, IsIconic, PrintWindow, RawRect, SelectObject, SendMessageTimeoutW,
    SetBrushOrgEx, SetStretchBltMode, StretchBlt, HDC,
};
use super::windows::{process_path, window_pid};
use crate::model::HWND;
use std::ffi::c_void;
use std::mem;

const WM_GETICON: u32 = 0x007f;
const SMTO_ABORTIFHUNG: u32 = 0x0002;
const GCLP_HICON: i32 = -14;
const GCLP_HICONSM: i32 = -34;
const DI_NORMAL: u32 = 0x0003;
const WHITE_BRUSH: i32 = 0;
const HALFTONE: i32 = 4;
const SRCCOPY: u32 = 0x00cc0020;
pub const ICON_SIZE: i32 = 32;
const PW_RENDERFULLCONTENT: u32 = 0x00000002;
const DIB_RGB_COLORS: u32 = 0;

struct Surface {
    dc: HDC,
    bitmap: *mut c_void,
    previous: *mut c_void,
    bits: *mut u8,
    width: i32,
    height: i32,
}

impl Surface {
    fn new(width: i32, height: i32) -> Option<Self> {
        if width <= 0 || height <= 0 || i64::from(width) * i64::from(height) > 4096 * 8192 {
            return None;
        }
        unsafe {
            let dc = CreateCompatibleDC(std::ptr::null_mut());
            if dc.is_null() {
                return None;
            }
            let mut info: BitmapInfoHeader = mem::zeroed();
            info.size = mem::size_of::<BitmapInfoHeader>() as u32;
            info.width = width;
            info.height = -height;
            info.planes = 1;
            info.bit_count = 32;
            let mut bits = std::ptr::null_mut();
            let bitmap = CreateDIBSection(
                dc,
                &info,
                DIB_RGB_COLORS,
                &mut bits,
                std::ptr::null_mut(),
                0,
            );
            if bitmap.is_null() {
                DeleteDC(dc);
                return None;
            }
            let previous = SelectObject(dc, bitmap);
            if previous.is_null() {
                DeleteObject(bitmap);
                DeleteDC(dc);
                return None;
            }
            Some(Self {
                dc,
                bitmap,
                previous,
                bits,
                width,
                height,
            })
        }
    }

    fn pixels(&self) -> Option<Vec<u8>> {
        unsafe {
            if GdiFlush() == 0 {
                return None;
            }
            let len = (self.width * self.height * 4) as usize;
            Some(std::slice::from_raw_parts(self.bits, len).to_vec())
        }
    }

    fn thumbnail(&self, max_width: i32) -> Option<(u32, u32, Vec<u8>)> {
        if self.width <= max_width {
            return Some((self.width as u32, self.height as u32, self.pixels()?));
        }
        let height = ((self.height * max_width + self.width / 2) / self.width).max(1);
        let output = Self::new(max_width, height)?;
        unsafe {
            SetStretchBltMode(output.dc, HALFTONE);
            SetBrushOrgEx(output.dc, 0, 0, std::ptr::null_mut());
            if StretchBlt(
                output.dc,
                0,
                0,
                max_width,
                height,
                self.dc,
                0,
                0,
                self.width,
                self.height,
                SRCCOPY,
            ) == 0
            {
                return None;
            }
        }
        Some((max_width as u32, height as u32, output.pixels()?))
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.previous);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}

pub fn capture_window(hwnd: HWND, max_width: i32) -> Option<(u32, u32, Vec<u8>)> {
    unsafe {
        let mut rect: RawRect = mem::zeroed();
        if IsIconic(hwnd) != 0 || GetWindowRect(hwnd, &mut rect) == 0 {
            return None;
        }
        let rect = raw_to_rect(rect);
        let surface = Surface::new(rect.width(), rect.height())?;
        if PrintWindow(hwnd, surface.dc, PW_RENDERFULLCONTENT) == 0 {
            return None;
        }
        let thumbnail = surface.thumbnail(max_width.max(1))?;
        if thumbnail
            .2
            .chunks_exact(4)
            .any(|pixel| pixel[..3] != [0, 0, 0])
        {
            Some(thumbnail)
        } else {
            None
        }
    }
}

#[cfg(test)]
pub(super) fn draw_client(hwnd: HWND) -> Option<(u32, u32, Vec<u8>)> {
    let rect = super::window_placement(hwnd)?.rect;
    let surface = Surface::new(rect.width(), rect.height())?;
    const WM_PRINTCLIENT: u32 = 0x318;
    const PRF_ERASEBKGND: isize = 8;
    const PRF_CLIENT: isize = 4;
    unsafe {
        super::ffi::SendMessageW(
            hwnd,
            WM_PRINTCLIENT,
            surface.dc as usize,
            PRF_CLIENT | PRF_ERASEBKGND,
        );
    }
    let mut pixels = surface.pixels()?;
    for pixel in pixels.chunks_exact_mut(4) {
        pixel.swap(0, 2);
        pixel[3] = 255;
    }
    Some((rect.width() as u32, rect.height() as u32, pixels))
}

fn draw_icon(icon: usize) -> Option<Vec<u8>> {
    if icon == 0 {
        return None;
    }
    let surface = Surface::new(ICON_SIZE, ICON_SIZE)?;
    unsafe {
        let brush = GetStockObject(WHITE_BRUSH);
        if DrawIconEx(
            surface.dc, 0, 0, icon, ICON_SIZE, ICON_SIZE, 0, brush, DI_NORMAL,
        ) == 0
        {
            return None;
        }
    }
    let mut pixels = surface.pixels()?;
    for pixel in pixels.chunks_exact_mut(4) {
        pixel.swap(0, 2);
        pixel[3] = 255;
    }
    Some(pixels)
}

pub fn window_icon(hwnd: HWND) -> Option<Vec<u8>> {
    unsafe {
        let mut icon = 0;
        for kind in [1, 2, 0] {
            if SendMessageTimeoutW(hwnd, WM_GETICON, kind, 0, SMTO_ABORTIFHUNG, 100, &mut icon) == 0
            {
                break;
            }
            if let Some(pixels) = draw_icon(icon) {
                return Some(pixels);
            }
        }
        for index in [GCLP_HICON, GCLP_HICONSM] {
            if let Some(pixels) = draw_icon(GetClassLongPtrW(hwnd, index)) {
                return Some(pixels);
            }
        }
        let mut path = process_path(window_pid(hwnd)?)?;
        path.push(0);
        let mut owned_icon = 0;
        if ExtractIconExW(path.as_ptr(), 0, &mut owned_icon, std::ptr::null_mut(), 1) != 1 {
            return None;
        }
        let pixels = draw_icon(owned_icon);
        DestroyIcon(owned_icon);
        pixels
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thumbnail_preserves_all_four_corners() {
        let source = Surface::new(800, 400).unwrap();
        let pixels = unsafe { std::slice::from_raw_parts_mut(source.bits, 800 * 400 * 4) };
        let colors = [[255, 0, 0], [0, 255, 0], [0, 0, 255], [255, 255, 255]];
        for (index, pixel) in pixels.chunks_exact_mut(4).enumerate() {
            let quadrant = (index / 800 / 200) * 2 + index % 800 / 400;
            pixel[..3].copy_from_slice(&colors[quadrant]);
        }
        let (width, height, scaled) = source.thumbnail(320).unwrap();
        assert_eq!((width, height), (320, 160));
        for (index, color) in [0, 319, 159 * 320, 160 * 320 - 1].into_iter().zip(colors) {
            assert_eq!(&scaled[index * 4..index * 4 + 3], &color);
        }
    }
}
