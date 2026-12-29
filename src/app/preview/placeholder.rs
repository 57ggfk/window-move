use crate::win32::ICON_SIZE;
use iced::widget::image;

pub(in crate::app) fn pending_preview() -> &'static image::Handle {
    static PENDING: std::sync::OnceLock<image::Handle> = std::sync::OnceLock::new();
    PENDING.get_or_init(|| notepad_placeholder(240, 136, None))
}

pub(super) fn fallback_icon() -> &'static image::Handle {
    static ICON: std::sync::OnceLock<image::Handle> = std::sync::OnceLock::new();
    ICON.get_or_init(|| {
        let mut pixels = Vec::with_capacity(32 * 32 * 4);
        for y in 0..32 {
            for x in 0..32 {
                let color = match (x, y) {
                    (5..=26, 11..=24) | (6..=8 | 11..=13, 7..=8) => [230, 241, 252, 255],
                    (2..=29, 4..=27) => [59, 111, 172, 255],
                    _ => [0; 4],
                };
                pixels.extend_from_slice(&color);
            }
        }
        image::Handle::from_rgba(32, 32, pixels)
    })
}

// Generate a frosted surface once from soft colour fields. It never receives
// window pixels: privacy mode must work even before the first capture.
pub(in crate::app) fn private_preview() -> &'static image::Handle {
    static FROST: std::sync::OnceLock<image::Handle> = std::sync::OnceLock::new();
    FROST.get_or_init(|| {
        let mut pixels = Vec::with_capacity(240 * 136 * 4);
        for y in 0..136 {
            for x in 0..240 {
                let glow = |cx: f32, cy: f32| {
                    let dx = (x as f32 - cx) / 66.;
                    let dy = (y as f32 - cy) / 48.;
                    (-(dx * dx + dy * dy) * 0.5).exp()
                };
                let sky = glow(34., 94.);
                let lilac = glow(203., 36.);
                let grain = ((x * 37 + y * 61 + x * y * 19) % 11) as f32;
                pixels.extend_from_slice(&[
                    (112. + 47. * sky + 81. * lilac + grain) as u8,
                    (142. + 69. * sky + 36. * lilac + grain) as u8,
                    (186. + 47. * sky + 51. * lilac + grain) as u8,
                    255,
                ]);
            }
        }
        image::Handle::from_rgba(240, 136, pixels)
    })
}

pub(in crate::app) fn pushpin() -> iced::widget::svg::Handle {
    static PIN: std::sync::OnceLock<iced::widget::svg::Handle> = std::sync::OnceLock::new();
    const ICON: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24">
      <defs>
        <linearGradient id="plastic">
          <stop stop-color="#be172d"/>
          <stop offset=".28" stop-color="#ff625b"/>
          <stop offset=".6" stop-color="#f62b37"/>
          <stop offset="1" stop-color="#ac0925"/>
        </linearGradient>
      </defs>
      <g transform="rotate(42 12 12)" stroke-linejoin="round">
        <path fill="white" stroke="white" stroke-width="2.1" d="M6 3Q12 1 18 3V6L16 7V11Q20 13 20 16H13.4L12 25L10.6 16H4Q4 13 8 11V7L6 6Z"/>
        <path fill="#495664" d="M10.4 15H13.6L12 25Z"/>
        <path fill="#c0ccd4" d="M11 15H12V22Z"/>
        <path fill="url(#plastic)" stroke="#8c0e24" stroke-width=".8" d="M6 3Q12 1 18 3V6L16 7V11Q20 13 20 16H4Q4 13 8 11V7L6 6Z"/>
        <path fill="#9e1026" d="M6 5.4Q12 6.3 18 5.4L16 7.3H8Z"/>
        <path fill="none" stroke="#ffb7a6" stroke-width="1.2" stroke-linecap="round" d="M8 3.9L12 3.6M10 8.5V11.5L7.5 13.6"/>
      </g>
    </svg>"##;
    PIN.get_or_init(|| iced::widget::svg::Handle::from_memory(ICON))
        .clone()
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
            for (dst, src) in pixels[start..start + stride]
                .chunks_exact_mut(4)
                .zip(source.chunks_exact(4))
            {
                let alpha = u16::from(src[3]);
                for channel in 0..3 {
                    dst[channel] = (255 - (255 - u16::from(src[channel])) * alpha / 255) as u8;
                }
            }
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
