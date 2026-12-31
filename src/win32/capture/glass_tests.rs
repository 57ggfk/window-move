use super::*;
use image::RgbaImage;

const WIDTH: i32 = 800;
const HEIGHT: i32 = 500;

// Render disposable high-contrast glyphs directly into the same type of DIB
// PrintWindow supplies. The fourth byte is deliberately left at zero.
fn fixture(ink: Option<u32>) -> Surface {
    #[link(name = "gdi32")]
    extern "system" {
        fn CreateFontW(
            height: i32,
            width: i32,
            angle: i32,
            orientation: i32,
            weight: i32,
            italic: u32,
            underline: u32,
            strike: u32,
            charset: u32,
            output: u32,
            clip: u32,
            quality: u32,
            family: u32,
            face: *const u16,
        ) -> *mut c_void;
        fn SetTextColor(dc: usize, color: u32) -> u32;
        fn TextOutW(dc: usize, x: i32, y: i32, text: *const u16, len: i32) -> i32;
    }
    let surface = Surface::new(WIDTH, HEIGHT).unwrap();
    let pixels =
        unsafe { std::slice::from_raw_parts_mut(surface.bits, (WIDTH * HEIGHT * 4) as usize) };
    for (i, pixel) in pixels.chunks_exact_mut(4).enumerate() {
        let (x, y) = (i as i32 % WIDTH, i as i32 / WIDTH);
        let color = if y < 72 {
            [60, 40, 36, 0]
        } else if x < 176 {
            [220, 106, 16, 0]
        } else if y > 355 && x < 490 {
            [32, 100, 230, 0]
        } else if y > 355 {
            [132, 172, 10, 0]
        } else if ink.is_some() && (312..332).contains(&y) && x % 2 == 0 {
            [0; 4]
        } else {
            [255, 255, 255, 0]
        };
        pixel.copy_from_slice(&color);
    }
    if let Some(color) = ink {
        assert_ne!(
            unsafe { SetTextColor(surface.dc as usize, color) },
            u32::MAX
        );
        let face: Vec<_> = "Microsoft YaHei\0".encode_utf16().collect();
        for (y, height, line) in [
            (88, 98, "季度 K7M 39"),
            (203, 44, "财务明细 692851 New York"),
            (272, 22, "Private 私密郵件 5319 合同編號 840762"),
        ] {
            let line: Vec<_> = line.encode_utf16().collect();
            unsafe {
                let font =
                    CreateFontW(-height, 0, 0, 0, 700, 0, 0, 0, 1, 0, 0, 4, 0, face.as_ptr());
                assert!(!font.is_null());
                let old = SelectObject(surface.dc, font);
                assert_ne!(
                    TextOutW(
                        surface.dc as usize,
                        206,
                        y,
                        line.as_ptr(),
                        line.len() as i32
                    ),
                    0
                );
                SelectObject(surface.dc, old);
                DeleteObject(font);
            }
        }
    }
    surface
}

#[test]
fn glass_obscures_bilingual_titles_digits_and_rules_at_display_sizes() {
    check_glass(0, "glass");
}

#[test]
fn glass_obscures_colored_lettering_at_display_sizes() {
    // Saturated green on white exercises the tighter color blur.
    check_glass(0x00cc00, "glass-green");
}

fn check_glass(color: u32, name: &str) {
    let render = |ink| {
        let (w, h, bytes) = fixture(ink)
            .glass(
                Rect {
                    right: WIDTH,
                    bottom: HEIGHT,
                    ..Rect::default()
                },
                // The strongest slider value is the privacy floor: it must keep
                // every lettering assertion true.
                GlassParams::for_blur(GLASS_BLUR_MAX),
            )
            .unwrap();
        RgbaImage::from_raw(w, h, bytes).unwrap()
    };
    let glass = render(Some(color));
    let background = render(None);
    for (width, height) in [(74, 46), (109, 68), (320, 200), (640, 400)] {
        let resize = |frame: &RgbaImage| {
            imageops::resize(frame, width, height, imageops::FilterType::Triangle)
        };
        let shown = resize(&glass);
        let blank = resize(&background);
        let mut largest_step = 0;
        let mut residual = 0;
        for y in height / 5..height * 2 / 3 {
            for x in width * 3 / 10..width * 9 / 10 {
                for channel in 0..3 {
                    let delta = |x, y| {
                        i16::from(blank[(x, y)][channel]) - i16::from(shown[(x, y)][channel])
                    };
                    let d = delta(x, y);
                    residual = residual.max(d.abs());
                    largest_step = largest_step
                        .max((d - delta(x + 1, y)).abs())
                        .max((d - delta(x, y + 1)).abs());
                }
            }
        }
        let left = shown[(width / 12, height / 2)];
        let bottom = shown[(width * 2 / 5, height * 9 / 10)];
        let separation = i16::from(left[0]) - i16::from(bottom[0]);
        let red = |y| shown[(width * 7 / 8, y)][2];
        let contrast = i16::from(red(height / 3)) - i16::from(red(height / 30));
        // Measure the 20–80% transition from orange (R=230) to green (R=10).
        // Use the bottom row to isolate the edge from lettering above it.
        let crossing = |threshold| {
            (width / 2..width)
                .find(|&x| shown[(x, height - 1)][2] <= threshold)
                .unwrap()
        };
        let start = crossing(186);
        let end = crossing(54);
        assert!(start > width / 2 && end < width * 3 / 4);
        let transition = end - start;
        eprintln!("{width}x{height}: separation={separation} header={contrast} transition={transition} step={largest_step} residual={residual}");
        if let Some(path) = std::env::var_os("WM_UI_SHOTS") {
            let path = std::path::PathBuf::from(path);
            std::fs::create_dir_all(&path).unwrap();
            let mut rgb = shown.clone();
            for pixel in rgb.pixels_mut() {
                pixel.0.swap(0, 2);
            }
            rgb.save(path.join(format!("{name}-{width}.png"))).unwrap();
        }
        assert!(separation >= 185 && contrast >= 130);
        assert!(
            transition <= (width * 7).div_ceil(100),
            "{transition} at {width}px"
        );
        // Bound the steepest one-pixel change due to the lettering alone.
        assert!(
            largest_step
                <= if width < 100 {
                    18
                } else if width < 200 {
                    13
                } else {
                    6
                }
        );
        assert!((30..=145).contains(&residual));
    }
}

#[test]
fn blur_slider_trades_clarity_for_privacy_monotonically() {
    let full = Rect {
        right: WIDTH,
        bottom: HEIGHT,
        ..Rect::default()
    };
    let render = |ink, blur| {
        let surface = fixture(ink);
        let bytes =
            unsafe { std::slice::from_raw_parts(surface.bits, (WIDTH * HEIGHT * 4) as usize) };
        let dib =
            ImageBuffer::<image::Rgba<u8>, &[u8]>::from_raw(WIDTH as u32, HEIGHT as u32, bytes)
                .unwrap();
        let (w, h, grid) = glass_grid(&dib, full, AERO.work_edge).unwrap();
        glass_filter(&grid, w, h, GlassParams::for_blur(blur))
    };
    // The lettering residual is what the text still contributes at one blur
    // strength: a stronger setting must never leave more of it behind.
    let residual = |blur| {
        let lettered = render(Some(0), blur);
        let blank = render(None, blur);
        lettered
            .chunks_exact(4)
            .zip(blank.chunks_exact(4))
            .map(|(a, b)| i16::from(a[0]).abs_diff(i16::from(b[0])))
            .max()
            .unwrap()
    };
    let mut previous = u16::MAX;
    for blur in [0, 20, 40, 60, 80, 100] {
        let current = residual(blur);
        assert!(
            current <= previous,
            "blur {blur} left more lettering than a clearer setting"
        );
        previous = current;
    }
    assert!(residual(GLASS_BLUR_MIN) > residual(GLASS_BLUR_MAX));
}
