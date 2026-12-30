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
    const ICON: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="13 9.5 36 47">
      <defs>
        <linearGradient id="needleGrad" x1="-1.35" y1="0" x2="1.35" y2="0" gradientUnits="userSpaceOnUse">
          <stop offset="0" stop-color="#f7fafc"/>
          <stop offset="0.38" stop-color="#d7e0e9"/>
          <stop offset="0.7" stop-color="#9aa7b6"/>
          <stop offset="1" stop-color="#677381"/>
        </linearGradient>
        <linearGradient id="bodyGrad" x1="-5.1" y1="0" x2="5.1" y2="0" gradientUnits="userSpaceOnUse">
          <stop offset="0" stop-color="#96101f"/>
          <stop offset="0.16" stop-color="#dc2938"/>
          <stop offset="0.36" stop-color="#ff6671"/>
          <stop offset="0.54" stop-color="#ee2939"/>
          <stop offset="0.82" stop-color="#c11526"/>
          <stop offset="1" stop-color="#870d1b"/>
        </linearGradient>
        <linearGradient id="skirtGrad" x1="-7" y1="0" x2="7" y2="5.5" gradientUnits="userSpaceOnUse">
          <stop offset="0" stop-color="#ff6570"/>
          <stop offset="0.42" stop-color="#ee2d3d"/>
          <stop offset="0.82" stop-color="#c01425"/>
          <stop offset="1" stop-color="#980e1d"/>
        </linearGradient>
        <linearGradient id="capTopGrad" x1="-6.5" y1="-21.5" x2="5.5" y2="-18" gradientUnits="userSpaceOnUse">
          <stop offset="0" stop-color="#ff8c93"/>
          <stop offset="0.4" stop-color="#f53a49"/>
          <stop offset="0.78" stop-color="#d1192a"/>
          <stop offset="1" stop-color="#a80f20"/>
        </linearGradient>
      </defs>
      <g transform="translate(28 35) rotate(32)">
        <path d="M -1.35 3.5 L 1.35 3.5 L 0.18 21.5 L -0.18 21.5 Z" fill="url(#needleGrad)" stroke="#5f6b79" stroke-width="0.42" stroke-linejoin="round"/>
        <path d="M -0.8 6.2 L -0.12 19.2" fill="none" stroke="#ffffff" stroke-width="0.58" stroke-linecap="round" opacity="0.85"/>
        <path d="M 0.96 4.8 L 0.18 19.6" fill="none" stroke="#505c69" stroke-width="0.36" stroke-linecap="round" opacity="0.45"/>

        <path d="M -5.2 -2.2 L 5.2 -2.2 C 5.7 -0.2 7.2 1.6 8.7 3.8 C 9.2 4.5 9.0 5.1 8.1 5.5 C 5.6 6.3 2.1 6.8 0 6.8 C -2.1 6.8 -5.6 6.3 -8.1 5.5 C -9.0 5.1 -9.2 4.5 -8.7 3.8 C -7.2 1.6 -5.7 -0.2 -5.2 -2.2 Z" fill="url(#skirtGrad)" stroke="#8f0e1c" stroke-width="0.62" stroke-linejoin="round"/>
        <path d="M -6.1 0.5 C -6.8 1.5 -7.5 2.4 -8.1 3.4" fill="none" stroke="#ffd5d8" stroke-width="0.8" stroke-linecap="round" opacity="0.42"/>
        <path d="M -7.2 4.8 C -4.8 5.7 -2.2 6.0 0 6.0 C 2.2 6.0 4.8 5.7 7.2 4.8" fill="none" stroke="#7e0b18" stroke-width="0.54" stroke-linecap="round" opacity="0.55"/>
        <path d="M -4.6 -17.5 L 4.6 -17.5 L 5.1 -1.9 L -5.1 -1.9 Z" fill="url(#bodyGrad)" stroke="#8c0d1b" stroke-width="0.58" stroke-linejoin="round"/>
        <rect x="-2.8" y="-15.6" width="1.5" height="9.8" rx="0.75" fill="#ffffff" opacity="0.33"/>
        <ellipse cx="0" cy="-16" rx="4.2" ry="1" fill="#720916" opacity="0.24"/>

        <ellipse cx="0" cy="-17.5" rx="8.2" ry="2.9" fill="#a21020" stroke="#7f0b18" stroke-width="0.55"/>
        <rect x="-8.2" y="-19.9" width="16.4" height="2.4" fill="#be1526"/>
        <path d="M -8.2 -19.9 L -8.2 -17.5 M 8.2 -19.9 L 8.2 -17.5" fill="none" stroke="#810c19" stroke-width="0.55"/>
        <ellipse cx="0" cy="-19.9" rx="8.2" ry="2.9" fill="url(#capTopGrad)" stroke="#860c19" stroke-width="0.58"/>
        <ellipse cx="-2.1" cy="-20.6" rx="3.2" ry="0.86" fill="#ffffff" opacity="0.38"/>
        <ellipse cx="-3.3" cy="-20.78" rx="1.15" ry="0.38" fill="#ffffff" opacity="0.82"/>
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
