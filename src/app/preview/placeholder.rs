use crate::win32::ICON_SIZE;
use iced::widget::image;

pub(in crate::app) fn pending_preview() -> &'static image::Handle {
    static PENDING: std::sync::OnceLock<image::Handle> = std::sync::OnceLock::new();
    PENDING.get_or_init(|| notepad_placeholder(240, 136, None))
}

pub(super) fn notepad_placeholder(
    width: usize,
    height: usize,
    icon: Option<&[u8]>,
) -> image::Handle {
    let mut pixels = vec![255u8; width * height * 4];
    let mut fill = |left: usize, top: usize, span: usize, rows: usize, color: [u8; 3]| {
        for row in pixels.chunks_exact_mut(width * 4).skip(top).take(rows) {
            for pixel in row.chunks_exact_mut(4).skip(left).take(span) {
                pixel[..3].copy_from_slice(&color);
            }
        }
    };
    let chrome = [221, 232, 246];
    let ink = [81, 100, 125];
    let line = [220, 227, 236];
    let white = [255, 255, 255];
    let tab_width = (width / 2).min(width - 84);
    fill(0, 0, width, 40, chrome);
    fill(8, 4, tab_width - 4, 36, white);
    fill(6, 6, tab_width, 34, white);
    if tab_width > 64 {
        fill(46, 20, tab_width - 58, 4, line);
    }
    fill(width - 74, 21, 11, 2, ink);
    fill(width - 47, 16, 11, 11, ink);
    fill(width - 45, 18, 7, 7, chrome);
    for offset in 0..11 {
        fill(width - 22 + offset, 16 + offset, 2, 2, ink);
        fill(width - 12 - offset, 16 + offset, 2, 2, ink);
    }
    fill(0, 40, width, 18, [247, 249, 252]);
    for start in [12, 46, 80] {
        fill(start, 47, 22, 4, [188, 200, 217]);
    }
    fill(0, 58, width, 1, line);
    fill(12, 70, 2, 13, [50, 117, 204]);
    fill(0, height - 11, width, 11, [242, 246, 251]);
    fill(0, height - 11, width, 1, line);
    if icon.is_none() {
        fill(15, 10, 20, 24, [85, 146, 205]);
        fill(17, 15, 16, 17, white);
        for top in [18, 23, 28] {
            fill(19, top, 12, 2, chrome);
        }
    }
    if let Some(icon) = icon {
        let stride = ICON_SIZE as usize * 4;
        for (row, source) in icon
            .chunks_exact(stride)
            .take(ICON_SIZE as usize)
            .enumerate()
        {
            let start = ((row + 6) * width + 10) * 4;
            pixels[start..start + stride].copy_from_slice(source);
        }
    }
    image::Handle::from_rgba(width as u32, height as u32, pixels)
}

#[test]
fn placeholder_preserves_icon_and_white_page() {
    let color = [41, 167, 208, 255];
    let icon = color.repeat((ICON_SIZE * ICON_SIZE) as usize);
    for (width, height) in [(240, 136), (128, 384), (560, 96)] {
        let image::Handle::Rgba { pixels, .. } = notepad_placeholder(width, height, Some(&icon))
        else {
            panic!("missing placeholder pixels");
        };
        for (left, top) in [(10, 6), (41, 37)] {
            let offset = (top * width + left) * 4;
            assert_eq!(&pixels[offset..offset + 4], &color);
        }
        let page = (75 * width + width / 2) * 4;
        assert_eq!(&pixels[page..page + 4], &[255; 4]);
        assert!(pixels.chunks_exact(4).all(|pixel| pixel[..3] != [0; 3]));
    }
}
