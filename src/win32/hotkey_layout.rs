use iced::keyboard::key::Code;

#[link(name = "user32")]
extern "system" {
    fn GetKeyboardLayout(thread: u32) -> isize;
    fn MapVirtualKeyExW(code: u32, map_type: u32, layout: isize) -> u32;
}

pub(crate) fn character_vk(code: Code) -> Option<u16> {
    let layout = unsafe { GetKeyboardLayout(0) };
    const MAPVK_VSC_TO_VK: u32 = 1;
    character_vk_with(code, |scan| unsafe {
        MapVirtualKeyExW(scan, MAPVK_VSC_TO_VK, layout)
    })
}

// iced's physical codes name US key positions. RegisterHotKey uses the VK
// assigned to that scan code by the active layout, even for non-Latin text.
fn character_vk_with(code: Code, map: impl FnOnce(u32) -> u32) -> Option<u16> {
    use Code::*;
    const ROWS: &[(u32, &[Code])] = &[
        (
            0x02,
            &[
                Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9, Digit0,
                Minus, Equal,
            ],
        ),
        (
            0x10,
            &[
                KeyQ,
                KeyW,
                KeyE,
                KeyR,
                KeyT,
                KeyY,
                KeyU,
                KeyI,
                KeyO,
                KeyP,
                BracketLeft,
                BracketRight,
            ],
        ),
        (
            0x1e,
            &[
                KeyA, KeyS, KeyD, KeyF, KeyG, KeyH, KeyJ, KeyK, KeyL, Semicolon, Quote, Backquote,
            ],
        ),
        (
            0x2b,
            &[
                Backslash, KeyZ, KeyX, KeyC, KeyV, KeyB, KeyN, KeyM, Comma, Period, Slash,
            ],
        ),
        (0x56, &[IntlBackslash]),
    ];
    let scan = ROWS.iter().find_map(|(base, row)| {
        row.iter()
            .position(|key| *key == code)
            .map(|index| base + index as u32)
    })?;
    let vk = map(scan);
    matches!(vk, 0x30..=0x39 | 0x41..=0x5a).then_some(vk as u16)
}

#[test]
fn recorder_uses_layout_vk_for_azerty_and_qwertz_positions() {
    let azerty = |scan| match scan {
        0x10 => 0x41, // US Q becomes A
        0x27 => 0x4d, // US semicolon becomes M
        0x32 => 0xbc, // US M becomes an OEM key
        _ => 0,
    };
    assert_eq!(character_vk_with(Code::KeyQ, azerty), Some(0x41));
    assert_eq!(character_vk_with(Code::Semicolon, azerty), Some(0x4d));
    assert_eq!(character_vk_with(Code::KeyM, azerty), None);
    let qwertz = |scan| match scan {
        0x15 => 0x5a,
        0x2c => 0x59,
        _ => 0,
    };
    assert_eq!(character_vk_with(Code::KeyY, qwertz), Some(0x5a));
    assert_eq!(character_vk_with(Code::KeyZ, qwertz), Some(0x59));
    assert_eq!(character_vk_with(Code::Numpad1, qwertz), None);
}

#[test]
#[ignore = "requires a private Windows desktop"]
fn shortcut_native_maps_installed_keyboard_layouts_without_switching() {
    #[link(name = "user32")]
    extern "system" {
        fn GetKeyboardLayoutList(count: i32, layouts: *mut isize) -> i32;
    }
    let count = unsafe { GetKeyboardLayoutList(0, std::ptr::null_mut()) };
    assert!(count > 0);
    let mut layouts = vec![0; count as usize];
    let copied = unsafe { GetKeyboardLayoutList(count, layouts.as_mut_ptr()) };
    assert!(copied > 0);
    for layout in &layouts[..copied as usize] {
        let map = |scan| unsafe { MapVirtualKeyExW(scan, 1, *layout) };
        eprintln!(
            "HKL={layout:x} KeyQ={:?} KeyY={:?}",
            character_vk_with(Code::KeyQ, map),
            character_vk_with(Code::KeyY, map)
        );
        assert_eq!(character_vk_with(Code::Digit1, map), Some(0x31));
        for (code, scan) in [(Code::KeyQ, 0x10), (Code::KeyY, 0x15)] {
            if let Some(vk) = character_vk_with(code, map) {
                const MAPVK_VK_TO_VSC: u32 = 0;
                assert_eq!(
                    unsafe { MapVirtualKeyExW(u32::from(vk), MAPVK_VK_TO_VSC, *layout) },
                    scan
                );
            }
        }
    }
}
