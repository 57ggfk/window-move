use super::*;
use image::RgbaImage;

const WIDTH: i32 = 800;
const HEIGHT: i32 = 500;

#[test]
fn glass_slider_broadens_both_step_edges_continuously() {
    // A unit step on each low-pass plane is the normalized profile of a
    // neutral edge or an isoluminant color edge before grading.
    let widths = |params: GlassParams| {
        [params.luma_radius, params.chroma_radius].map(|radius| {
            let mut step = [0.; 512];
            step[256..].fill(1.);
            box_blur(&mut step, 512, 1, radius, params.passes);
            let crossing = |level: f32| {
                let x = step.iter().position(|&v| v >= level).unwrap();
                (x - 1) as f32 + (level - step[x - 1]) / (step[x] - step[x - 1])
            };
            crossing(0.8) - crossing(0.2)
        })
    };
    let profile: Vec<_> = (0..=100)
        .map(|b| widths(GlassParams::for_blur(b)))
        .collect();
    for blur in (1..=100).rev() {
        let params = GlassParams::for_blur(blur);
        let prev = GlassParams::for_blur(blur - 1);
        assert!(
            params.luma_radius >= prev.luma_radius && params.chroma_radius >= prev.chroma_radius
        );
    }
    let old_min = widths(GlassParams {
        luma_radius: 3.0,
        chroma_radius: 2.0,
        ..AERO
    });
    for b in [0, 40, 50, 75, 100] {
        eprintln!("{b}: Y/C widths {:?}", profile[b]);
    }
    for channel in 0..2 {
        let width = |b: usize| profile[b][channel];
        assert!(width(0) > 0.6 && width(0) < width(50));
        assert!(width(50) < old_min[channel] && width(50) < width(75));
        assert!((width(75) / old_min[channel] - 1.).abs() <= 0.1);
        assert!(width(75) < width(100));
        for b in 1..=100 {
            assert!(width(b) > width(b - 1), "channel {channel} stalled at {b}");
        }
    }
    assert_eq!(AERO, GlassParams::for_blur(GLASS_BLUR_DEFAULT));
}

#[test]
fn glass_keeps_neutral_ramps_ordered_at_every_depth() {
    for across in [0.0, 0.52, 1.0] {
        for depth in [0.0, 0.5, 1.0] {
            let neutral = |level| grade(level, [0.0; 3], depth, across, AERO.saturation);
            assert_eq!(neutral(0.0), [0; 3]);
            let mut previous = [0; 3];
            for level in 1..=255 {
                let current = neutral(level as f32);
                for channel in 0..3 {
                    assert!(current[channel] >= previous[channel]);
                    assert!(current[channel] < 255);
                }
                previous = current;
            }
            assert!(neutral(16.0)[2] >= 12);
            assert!(neutral(255.0)[1] > neutral(248.0)[1]);
            let [b, g, r] = neutral(255.0);
            let y = 0.114 * b as f32 + 0.587 * g as f32 + 0.299 * r as f32;
            assert!(
                (242.0..=252.0).contains(&y) && b.abs_diff(r) <= 6,
                "white {r}/{g}/{b}"
            );
        }
    }
}

#[test]
fn glass_preserves_light_panels_and_adds_a_subtle_cool_highlight() {
    let (width, height) = (512, 48);
    let source = RgbaImage::from_fn(width, height, |x, _| {
        let level = [224, 240, 248, 255][(x / 128) as usize];
        Rgba([level, level, level, 0])
    });
    let dib = ImageBuffer::from_raw(width, height, source.as_raw().as_slice()).unwrap();
    let rect = Rect {
        right: width as i32,
        bottom: height as i32,
        ..Rect::default()
    };
    for blur in [
        GLASS_BLUR_MIN,
        40,
        GLASS_BLUR_DEFAULT,
        52,
        75,
        GLASS_BLUR_MAX,
    ] {
        let (_, _, pixels) = glass_pixels(&dib, rect, GlassParams::for_blur(blur)).unwrap();
        let glass = RgbaImage::from_raw(width, height, pixels).unwrap();
        assert!(glass.pixels().all(|p| p[3] == 255 && p.0[..3] != [255; 3]));
        for y in [0, height / 2, height - 1] {
            let panels = [64, 192, 320, 448].map(|x| glass[(x, y)]);
            eprintln!("{blur} row {y}: {panels:?}");
            for pair in panels.windows(2) {
                let luma = |p: Rgba<u8>| {
                    0.114 * f32::from(p[0]) + 0.587 * f32::from(p[1]) + 0.299 * f32::from(p[2])
                };
                assert!(luma(pair[1]) - luma(pair[0]) >= 3.0);
                assert!(
                    pair[1][1].saturating_sub(pair[0][1]) >= 6,
                    "{blur} at {y}: {panels:?}"
                );
            }
            let [blue, green, red, alpha] = panels[3].0;
            assert!(blue < 255 && blue > green && green > red && red >= 200);
            assert_eq!(alpha, 255);
        }
        let highlight = glass[(448, 0)][1].saturating_sub(glass[(448, height - 1)][1]);
        assert!((5..=20).contains(&highlight));
    }
}

#[test]
fn glass_default_keeps_the_report_colors_vivid() {
    let surface = fixture(None);
    let (width, height, pixels) = surface
        .glass(
            Rect {
                right: WIDTH,
                bottom: HEIGHT,
                ..Rect::default()
            },
            GlassParams::for_blur(GLASS_BLUR_DEFAULT),
        )
        .unwrap();
    let glass = RgbaImage::from_raw(width, height, pixels).unwrap();
    // Sample the blue sidebar, orange panel and green panel in BGRA order.
    let blue = glass[(width / 10, height / 2)];
    let orange = glass[(width * 2 / 5, height * 9 / 10)];
    let green = glass[(width * 4 / 5, height * 9 / 10)];
    assert!(blue[0] >= 230 && blue[2] < 40);
    assert!(orange[2] >= 230 && orange[0] < 40);
    assert!(green[1] >= 190 && green[2] < 40);
}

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
fn glass_keeps_report_chroma_and_distinct_type_sizes() {
    let full = Rect {
        right: WIDTH,
        bottom: HEIGHT,
        ..Rect::default()
    };
    let (w, h, grid) = fixture(Some(0)).glass_grid(full, AERO.work_edge).unwrap();
    let (_, _, blank) = fixture(None).glass_grid(full, AERO.work_edge).unwrap();
    // Mean channel spans of this GDI fixture in v0.2.0 at 0/40/0/100.
    for (blur, baseline) in [(0, 110.84), (50, 109.54), (75, 110.84), (100, 104.28)] {
        let params = GlassParams::for_blur(blur);
        let image = glass_filter(&grid, w, h, params);
        let background = glass_filter(&blank, w, h, params);
        let span = image
            .chunks_exact(4)
            .map(|pixel| {
                let rgb = &pixel[..3];
                u32::from(rgb.iter().max().unwrap() - rgb.iter().min().unwrap())
            })
            .sum::<u32>() as f32
            / (w * h) as f32;
        assert!(span >= 0.95 * baseline, "blur={blur} span={span}");
        // Measure the text contribution in each line, excluding the rule.
        let metrics = [(88, 200), (203, 268), (272, 308)].map(|(top, bottom)| {
            let delta = |i: usize| i16::from(background[4 * i]) - i16::from(image[4 * i]);
            let mut residual = 0;
            let mut step = 0;
            for y in top * h as usize / HEIGHT as usize..bottom * h as usize / HEIGHT as usize {
                for x in 150..490 {
                    let i = y * w as usize + x;
                    residual = residual.max(delta(i).abs());
                    step = step
                        .max((delta(i) - delta(i + 1)).abs())
                        .max((delta(i) - delta(i + w as usize)).abs());
                }
            }
            (residual, step)
        });
        eprintln!("blur={blur} span={span:.2} title/input/body={metrics:?}");
        // Calibrated on 98/44/22 px text. A sharp input line and a softer
        // body are intentional at 50. check_glass covers maximum privacy.
        let bounds = match blur {
            0 => [
                (210..=255, 120..=230),
                (205..=255, 120..=230),
                (185..=255, 100..=230),
            ],
            50 => [
                (220..=255, 38..=55),
                (155..=215, 29..=48),
                (115..=185, 21..=35),
            ],
            75 => [
                (200..=255, 27..=41),
                (125..=193, 17..=31),
                (90..=160, 14..=26),
            ],
            _ => continue,
        };
        for ((residual, step), (residual_range, step_range)) in metrics.into_iter().zip(bounds) {
            assert!(
                residual_range.contains(&residual) && step_range.contains(&step),
                "blur={blur} metrics={metrics:?}"
            );
        }
    }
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
    for blur in [0, 20, 40, 50, 60, 75, 80, 100] {
        let current = residual(blur);
        eprintln!("blur={blur} residual={current}");
        assert!(
            current <= previous,
            "blur {blur} left more lettering than a clearer setting"
        );
        previous = current;
    }
    assert!(residual(GLASS_BLUR_MIN) > residual(GLASS_BLUR_MAX));
}
