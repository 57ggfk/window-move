use super::ffi::{
    Bitmap as NativeBitmap, BitmapInfoHeader, CreateCompatibleDC, CreateDIBSection, DeleteDC,
    DeleteObject, DestroyIcon, DrawIconEx, ExtractIconExW, GdiFlush, GetClassLongPtrW, GetIconInfo,
    GetObjectW, GetStockObject, IconInfo, PrintWindow, SelectObject, SendMessageTimeoutW,
    SetBrushOrgEx, SetStretchBltMode, StretchBlt, HDC,
};
use super::windows::{is_managed, process_path, window_pid};
use crate::ignore::IgnoreRule;
use crate::model::{Rect, WindowInfo, HWND};
use crate::settings::PrivacyMode;
use image::{imageops, ImageBuffer, Rgba};
use std::ffi::c_void;
use std::mem;

#[cfg(test)]
mod desktop;
mod frame;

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

#[cfg(test)]
thread_local! {
    pub(crate) static PRINTS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

struct Surface {
    dc: HDC,
    bitmap: *mut c_void,
    previous: *mut c_void,
    bits: *mut u8,
    width: i32,
    height: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IconImage {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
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

    fn pixels(&self) -> Option<&[u8]> {
        unsafe {
            if GdiFlush() == 0 {
                return None;
            }
            let len = (self.width * self.height * 4) as usize;
            Some(std::slice::from_raw_parts(self.bits, len))
        }
    }

    fn thumbnail(&self, source: Rect, max_width: i32) -> Option<(u32, u32, Vec<u8>)> {
        let width = source.width().min(max_width.max(1));
        if width == self.width && source.height() == self.height {
            return Some((
                self.width as u32,
                self.height as u32,
                self.pixels()?.to_vec(),
            ));
        }
        let height = ((source.height() * width + source.width() / 2) / source.width()).max(1);
        let output = Self::new(width, height)?;
        unsafe {
            SetStretchBltMode(output.dc, HALFTONE);
            SetBrushOrgEx(output.dc, 0, 0, std::ptr::null_mut());
            if StretchBlt(
                output.dc,
                0,
                0,
                width,
                height,
                self.dc,
                source.left,
                source.top,
                source.width(),
                source.height(),
                SRCCOPY,
            ) == 0
            {
                return None;
            }
        }
        Some((width as u32, height as u32, output.pixels()?.to_vec()))
    }

    fn glass(&self, frame: Rect) -> Option<(u32, u32, Vec<u8>)> {
        // Borrow the temporary BGRA DIB. Never copy the full frame into a
        // thumbnail, even for tiny windows or a high-DPI layout.
        let width = frame.width() as u32;
        let height = frame.height() as u32;
        let dib = ImageBuffer::<Rgba<u8>, _>::from_raw(
            self.width as u32,
            self.height as u32,
            self.pixels()?,
        )?;
        let source = imageops::crop_imm(&dib, frame.left as u32, frame.top as u32, width, height);
        let edge = width.max(height);
        let fit = |n: u32, limit: u32| {
            let scaled = u64::from(n) * u64::from(limit) + u64::from(edge / 2);
            (scaled / u64::from(edge)).max(1) as u32
        };
        // Keep at least 32 source pixels per long-edge cell on small windows.
        let grid = (edge / 32).clamp(1, 25);
        let mut cells = imageops::thumbnail(&*source, fit(width, grid), fit(height, grid));
        for pixel in cells.pixels_mut() {
            pixel[3] = 255;
        }
        // Keep color boundaries tighter than the neutral component shared by
        // all three channels. Both blurs work only on the reduced grid.
        let mut color = imageops::blur(&cells, 0.85);
        let soft = imageops::blur(&cells, 1.10);
        let sum = |p: &Rgba<u8>| i16::from(p[0]) + i16::from(p[1]) + i16::from(p[2]);
        for (pixel, smooth) in color.pixels_mut().zip(soft.pixels()) {
            // Replace the mean with the softer one to obscure text contrast.
            let offset = (sum(smooth) - sum(pixel)) / 3;
            for channel in &mut pixel.0[..3] {
                *channel = (i16::from(*channel) + offset).clamp(0, 255) as u8;
            }
            pixel[3] = 194;
        }
        let (w, h) = (fit(width, 256), fit(height, 256));
        let glass = imageops::resize(&color, w, h, imageops::FilterType::Triangle);
        Some((w, h, glass.into_raw()))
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

pub(crate) fn may_capture(win: &WindowInfo, rules: &[IgnoreRule]) -> bool {
    is_managed(win, rules) && capture_allowed(win.hwnd)
}

// The desktop watcher already enumerates managed targets under the current
// ignore rules. Probe affinity without fetching every window title twice.
pub(crate) fn capture_allowed(hwnd: HWND) -> bool {
    use windows::Win32::{Foundation, UI::WindowsAndMessaging::GetWindowDisplayAffinity};
    let mut affinity = 0;
    unsafe {
        GetWindowDisplayAffinity(Foundation::HWND(hwnd as _), &mut affinity).is_ok()
            && affinity == 0
    }
}

pub fn capture_window(
    win: &WindowInfo,
    rules: &[IgnoreRule],
    mode: PrivacyMode,
    max_width: i32,
    active: impl Fn() -> bool,
) -> Option<(u32, u32, Vec<u8>)> {
    let hwnd = win.hwnd;
    if mode == PrivacyMode::Hidden || !active() || !may_capture(win, rules) {
        return None;
    }
    let physical = frame::PhysicalPixels::enter();
    let before = frame::Frame::read(hwnd, physical.as_ref())?;
    let surface = Surface::new(before.paint.width(), before.paint.height())?;
    if !active() {
        return None;
    }
    #[cfg(test)]
    PRINTS.set(PRINTS.get() + 1);
    if unsafe { PrintWindow(hwnd, surface.dc, PW_RENDERFULLCONTENT) } == 0
        || !active()
        || !may_capture(win, rules)
        || frame::Frame::read(hwnd, physical.as_ref())? != before
    {
        return None;
    }
    // BI_RGB's fourth byte is reserved. Neither it nor black RGB identifies padding.
    if mode == PrivacyMode::Glass {
        surface.glass(before.source)
    } else {
        surface.thumbnail(before.source, max_width)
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
    let mut pixels = surface.pixels()?.to_vec();
    for pixel in pixels.chunks_exact_mut(4) {
        pixel.swap(0, 2);
        pixel[3] = 255;
    }
    Some((rect.width() as u32, rect.height() as u32, pixels))
}

fn native_icon_size(icon: usize) -> Option<i32> {
    let mut info: IconInfo = unsafe { mem::zeroed() };
    if unsafe { GetIconInfo(icon, &mut info) } == 0 {
        return None;
    }
    let bitmap = if info.color != 0 {
        info.color
    } else {
        info.mask
    };
    let mut native: NativeBitmap = unsafe { mem::zeroed() };
    let read = bitmap != 0
        && unsafe {
            GetObjectW(
                bitmap as *mut c_void,
                mem::size_of::<NativeBitmap>() as i32,
                &mut native as *mut NativeBitmap as *mut c_void,
            )
        } != 0;
    let size = read.then(|| {
        let height = if info.color != 0 {
            native.height
        } else {
            native.height / 2
        };
        native.width.min(height)
    });
    unsafe {
        if info.mask != 0 {
            DeleteObject(info.mask as *mut c_void);
        }
        if info.color != 0 {
            DeleteObject(info.color as *mut c_void);
        }
    }
    size.filter(|side| *side > 0)
}

fn draw_icon(icon: usize, size: i32) -> Option<IconImage> {
    if icon == 0 {
        return None;
    }
    let size = native_icon_size(icon).map_or(size, |native| size.min(native));
    if size <= 0 {
        return None;
    }
    let surface = Surface::new(size, size)?;
    let draw = |background| unsafe {
        DrawIconEx(
            surface.dc,
            0,
            0,
            icon,
            size,
            size,
            0,
            GetStockObject(background),
            DI_NORMAL,
        ) != 0
    };
    // Recover straight alpha for both masked and 32-bit icons. Keeping the
    // white brush background would add a white square to every dark row.
    const BLACK_BRUSH: i32 = 4;
    draw(BLACK_BRUSH).then_some(())?;
    let mut pixels = surface.pixels()?.to_vec();
    draw(WHITE_BRUSH).then_some(())?;
    for (pixel, white) in pixels
        .chunks_exact_mut(4)
        .zip(surface.pixels()?.chunks_exact(4))
    {
        let alpha = 255 - white[0].saturating_sub(pixel[0]);
        pixel.swap(0, 2);
        pixel[3] = alpha;
        if alpha != 0 {
            for channel in &mut pixel[..3] {
                *channel = (u16::from(*channel) * 255 / u16::from(alpha)).min(255) as u8;
            }
        }
    }
    pixels
        .chunks_exact(4)
        .any(|p| p[3] != 0)
        .then_some(IconImage {
            width: size as u32,
            height: size as u32,
            pixels,
        })
}

pub fn window_icon(hwnd: HWND, size: i32) -> Option<IconImage> {
    unsafe {
        let mut icon = 0;
        let dpi = (96 * size / ICON_SIZE) as isize;
        for kind in [1, 2, 0] {
            if SendMessageTimeoutW(
                hwnd,
                WM_GETICON,
                kind,
                dpi,
                SMTO_ABORTIFHUNG,
                100,
                &mut icon,
            ) == 0
            {
                break;
            }
            if let Some(pixels) = draw_icon(icon, size) {
                return Some(pixels);
            }
        }
        for index in [GCLP_HICON, GCLP_HICONSM] {
            if let Some(pixels) = draw_icon(GetClassLongPtrW(hwnd, index), size) {
                return Some(pixels);
            }
        }
        let mut path = process_path(window_pid(hwnd)?)?;
        path.push(0);
        let mut owned_icon = 0;
        if ExtractIconExW(path.as_ptr(), 0, &mut owned_icon, std::ptr::null_mut(), 1) != 1 {
            return None;
        }
        let pixels = draw_icon(owned_icon, size);
        DestroyIcon(owned_icon);
        pixels
    }
}

#[cfg(test)]
mod glass_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::windows::ffi::OsStrExt;
    use std::path::PathBuf;

    fn push_u16(bytes: &mut Vec<u8>, value: u16) {
        bytes.extend_from_slice(&value.to_le_bytes());
    }

    fn push_u32(bytes: &mut Vec<u8>, value: u32) {
        bytes.extend_from_slice(&value.to_le_bytes());
    }

    fn push_i32(bytes: &mut Vec<u8>, value: i32) {
        bytes.extend_from_slice(&value.to_le_bytes());
    }

    fn write_icon_fixture(size: usize) -> PathBuf {
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let mask_stride = size.div_ceil(32) * 4;
        let pixels = size * size * 4;
        let mask = mask_stride * size;
        let image_size = 40 + pixels + mask;
        let mut bytes = Vec::with_capacity(22 + image_size);
        push_u16(&mut bytes, 0);
        push_u16(&mut bytes, 1);
        push_u16(&mut bytes, 1);
        bytes.push(size as u8);
        bytes.push(size as u8);
        bytes.extend_from_slice(&[0, 0]);
        push_u16(&mut bytes, 1);
        push_u16(&mut bytes, 32);
        push_u32(&mut bytes, image_size as u32);
        push_u32(&mut bytes, 22);

        push_u32(&mut bytes, 40);
        push_i32(&mut bytes, size as i32);
        push_i32(&mut bytes, (size * 2) as i32);
        push_u16(&mut bytes, 1);
        push_u16(&mut bytes, 32);
        push_u32(&mut bytes, 0);
        push_u32(&mut bytes, (pixels + mask) as u32);
        push_i32(&mut bytes, 0);
        push_i32(&mut bytes, 0);
        push_u32(&mut bytes, 0);
        push_u32(&mut bytes, 0);

        let transparent = |x: usize, y: usize| {
            let edge = (size / 8).max(1);
            x < edge || y < edge || x >= size - edge || y >= size - edge
        };
        let ring = |x: usize, y: usize| {
            let edge = (size / 8).max(1);
            let outer = edge + (size / 8).max(2);
            x < outer || y < outer || x >= size - outer || y >= size - outer
        };
        let mut mask_rows = vec![vec![0u8; mask_stride]; size];
        for dib_row in 0..size {
            let y = size - 1 - dib_row;
            for x in 0..size {
                let color = if transparent(x, y) {
                    mask_rows[dib_row][x / 8] |= 1 << (7 - (x % 8));
                    [0, 0, 0, 0]
                } else if ring(x, y) {
                    [255, 220, 0, 128]
                } else {
                    [0, 120, 255, 255]
                };
                bytes.extend_from_slice(&color);
            }
        }
        for row in mask_rows {
            bytes.extend_from_slice(&row);
        }
        let index = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "window-move-icon-fixture-{}-{index}-{size}.ico",
            std::process::id()
        ));
        std::fs::write(&path, bytes).unwrap();
        path
    }

    pub(super) fn load_icon_fixture(size: usize) -> (usize, PathBuf) {
        let path = write_icon_fixture(size);
        let mut wide: Vec<u16> = path.as_os_str().encode_wide().collect();
        wide.push(0);
        let icon = unsafe {
            super::super::ffi::LoadImageW(
                0,
                wide.as_ptr(),
                1,
                size as i32,
                size as i32,
                0x0000_0010,
            )
        };
        assert_ne!(icon, 0, "failed to load synthetic ICO {path:?}");
        (icon, path)
    }

    fn pixel(pixels: &[u8], side: usize, x: usize, y: usize) -> &[u8] {
        let offset = (y * side + x) * 4;
        &pixels[offset..offset + 4]
    }

    #[test]
    fn synthetic_colored_icons_preserve_transparency_and_native_size() {
        for source in [16usize, 32] {
            let (icon, path) = load_icon_fixture(source);
            for requested in [16usize, 32, 64, 128] {
                let rendered = draw_icon(icon, requested as i32)
                    .unwrap_or_else(|| panic!("missing {requested}px render of {source}px icon"));
                let side = requested.min(source);
                assert_eq!(
                    rendered.pixels.len(),
                    side * side * 4,
                    "{source}px source hard-upscaled for a {requested}px request"
                );
                assert_eq!(
                    (rendered.width, rendered.height),
                    (side as u32, side as u32)
                );
                for (x, y) in [(0, 0), (side - 1, 0), (0, side - 1), (side - 1, side - 1)] {
                    assert_eq!(
                        pixel(&rendered.pixels, side, x, y)[3],
                        0,
                        "transparent corner became opaque at {source}->{requested}"
                    );
                }
                let center = pixel(&rendered.pixels, side, side / 2, side / 2);
                assert_eq!(center[3], 255);
                assert!(center[0] > 220 && center[1] > 80 && center[2] < 20);
                if requested == source {
                    let edge = (source / 8).max(1) + (source / 8).max(2) - 1;
                    let colored = pixel(&rendered.pixels, side, side / 2, edge);
                    assert!(
                        (80..=190).contains(&colored[3]),
                        "semi-transparent cyan edge lost alpha at {source}px: {colored:?}"
                    );
                    assert!(
                        colored[1] > colored[0] + 60 && colored[2] > colored[0] + 80,
                        "semi-transparent cyan edge shifted hue at {source}px: {colored:?}"
                    );
                }
            }
            unsafe {
                super::super::ffi::DestroyIcon(icon);
            }
            let _ = std::fs::remove_file(path);
        }
    }

    #[test]
    fn glass_keeps_broad_colors_and_black_content_but_discards_fine_detail() {
        let sample = |invert: bool| {
            let surface = Surface::new(512, 256).unwrap();
            let pixels = unsafe { std::slice::from_raw_parts_mut(surface.bits, 512 * 256 * 4) };
            for (i, pixel) in pixels.chunks_exact_mut(4).enumerate() {
                let x = i % 512;
                let light = (x % 2 == 0) ^ invert;
                let value = if light { 255 } else { 65 };
                let color = if x < 256 {
                    [value, 10, 20]
                } else {
                    [20, 10, value]
                };
                pixel[..3].copy_from_slice(&color);
            }
            surface
                .glass(Rect {
                    right: 512,
                    bottom: 256,
                    ..Rect::default()
                })
                .unwrap()
        };
        let (width, height, pixels) = sample(false);
        assert_eq!((width, height), (256, 128));
        assert_eq!(pixels, sample(true).2);
        assert!(pixels[0] > pixels[2] + 100);
        assert!(pixels[1022] > pixels[1020] + 100);
        assert!(pixels.chunks_exact(4).all(|p| (150..220).contains(&p[3])));
        for (w, h) in [(2, 2), (1, 900), (900, 1), (200, 400)] {
            let surface = Surface::new(w, h).unwrap();
            let bytes =
                unsafe { std::slice::from_raw_parts_mut(surface.bits, (w * h * 4) as usize) };
            bytes.fill(0);
            let full = Rect {
                right: w,
                bottom: h,
                ..Rect::default()
            };
            let (_, _, black) = surface.glass(full).unwrap();
            assert!(black.chunks_exact(4).all(|p| p[0] <= 3 && p[3] == 194));
            unsafe { std::ptr::write_bytes(surface.bits, 100, (w * h * 4) as usize) };
            let (width, height, _) = surface.glass(full).unwrap();
            assert_eq!(width.max(height), 256);
            assert!(width.min(height) >= 1);
        }
    }

    #[test]
    fn visible_source_retains_asymmetric_edges_at_native_and_reduced_sizes() {
        let surface = Surface::new(124, 82).unwrap();
        let source = Rect {
            left: 9,
            top: 2,
            right: 109,
            bottom: 72,
        };
        let pixels = unsafe { std::slice::from_raw_parts_mut(surface.bits, 124 * 82 * 4) };
        for (index, pixel) in pixels.chunks_exact_mut(4).enumerate() {
            let (x, y) = ((index % 124) as i32, (index / 124) as i32);
            let shade = if !source.contains(x, y) {
                255
            } else if !(11..107).contains(&x) || !(4..70).contains(&y) {
                45
            } else {
                0
            };
            pixel.copy_from_slice(&[shade, shade, shade, 0]);
        }
        for width in [100, 50] {
            let (w, h, bytes) = surface.thumbnail(source, width).unwrap();
            assert_eq!((w, h), (width as u32, width as u32 * 7 / 10));
            for index in [0, w - 1, w * (h - 1), w * h - 1] {
                assert_eq!(bytes[index as usize * 4], 45);
            }
            assert_eq!(bytes[((h / 2 * w + w / 2) * 4) as usize], 0);
        }
        let (w, h, pixels) = surface.glass(source).unwrap();
        assert_eq!((w, h), (256, 179));
        assert!(pixels.chunks_exact(4).all(|p| p[0] < 50 && p[3] == 194));
    }

    #[test]
    fn thumbnail_preserves_all_four_corners() {
        let source = Surface::new(800, 400).unwrap();
        let pixels = unsafe { std::slice::from_raw_parts_mut(source.bits, 800 * 400 * 4) };
        let colors = [[255, 0, 0], [0, 255, 0], [0, 0, 255], [255, 255, 255]];
        for (index, pixel) in pixels.chunks_exact_mut(4).enumerate() {
            let quadrant = (index / 800 / 200) * 2 + index % 800 / 400;
            pixel[..3].copy_from_slice(&colors[quadrant]);
        }
        let full = Rect {
            right: 800,
            bottom: 400,
            ..Rect::default()
        };
        let (width, height, scaled) = source.thumbnail(full, 320).unwrap();
        assert_eq!((width, height), (320, 160));
        for (index, color) in [0, 319, 159 * 320, 160 * 320 - 1].into_iter().zip(colors) {
            assert_eq!(&scaled[index * 4..index * 4 + 3], &color);
        }
    }
}
