//! Terjemahan kode tombol virtual Windows (`VK_*`) ke penomoran evdev yang dipakai overlay keystroke
//! (`recco_gst::keystroke_overlay::Input`). Murni tabel: tidak menyentuh OS, jadi diuji di semua OS.

/// Kode evdev untuk `vk`, atau `None` bila tombol tidak dikenal overlay.
#[must_use]
pub fn evdev_code(vk: u32) -> Option<u16> {
    const LETTERS: [u16; 26] = [
        30, 48, 46, 32, 18, 33, 34, 35, 23, 36, 37, 38, 50, 49, 24, 25, 16, 19, 31, 20, 22, 47, 17,
        45, 21, 44,
    ];
    const DIGITS: [u16; 10] = [11, 2, 3, 4, 5, 6, 7, 8, 9, 10];
    Some(match vk {
        0x41..=0x5A => LETTERS[(vk - 0x41) as usize],
        0x30..=0x39 => DIGITS[(vk - 0x30) as usize],
        0x70..=0x79 => 59 + (vk - 0x70) as u16,
        0x7A => 87,
        0x7B => 88,
        0x08 => 14,
        0x09 => 15,
        0x0D => 28,
        0x14 => 58,
        0x1B => 1,
        0x20 => 57,
        0x21 => 104,
        0x22 => 109,
        0x23 => 107,
        0x24 => 102,
        0x25 => 105,
        0x26 => 103,
        0x27 => 106,
        0x28 => 108,
        0x2D => 110,
        0x2E => 111,
        0x5B => 125,
        0x5C => 126,
        0xA0 | 0x10 => 42,
        0xA1 => 54,
        0xA2 | 0x11 => 29,
        0xA3 => 97,
        0xA4 | 0x12 => 56,
        0xA5 => 100,
        0xBA => 39,
        0xBB => 13,
        0xBC => 51,
        0xBD => 12,
        0xBE => 52,
        0xBF => 53,
        0xC0 => 41,
        0xDB => 26,
        0xDC => 43,
        0xDD => 27,
        0xDE => 40,
        _ => return None,
    })
}

/// Kode tombol tetikus (`BTN_LEFT`, `BTN_RIGHT`, `BTN_MIDDLE`) dari nomor tombol 0..=2.
#[must_use]
pub fn mouse_code(button: u8) -> Option<u16> {
    match button {
        0 => Some(0x110),
        1 => Some(0x111),
        2 => Some(0x112),
        _ => None,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn letters_digits_and_modifiers_follow_evdev() {
        assert_eq!(evdev_code(u32::from(b'A')), Some(30));
        assert_eq!(evdev_code(u32::from(b'Q')), Some(16));
        assert_eq!(evdev_code(u32::from(b'Z')), Some(44));
        assert_eq!(evdev_code(u32::from(b'1')), Some(2));
        assert_eq!(evdev_code(u32::from(b'0')), Some(11));
        assert_eq!(evdev_code(0x70), Some(59));
        assert_eq!(evdev_code(0x79), Some(68));
        assert_eq!(evdev_code(0x7B), Some(88));
        assert_eq!(evdev_code(0xA2), Some(29));
        assert_eq!(evdev_code(0xA0), Some(42));
        assert_eq!(evdev_code(0xFF), None);
    }

    #[test]
    fn every_mapped_code_is_unique_per_physical_key() {
        let mut seen = std::collections::HashMap::new();
        // Tombol umum (bukan VK_SHIFT/CONTROL/MENU generik yang sengaja berbagi kode dengan sisi kirinya).
        for vk in (0u32..=0xFF).filter(|v| ![0x10, 0x11, 0x12].contains(v)) {
            if let Some(code) = evdev_code(vk) {
                assert!(
                    seen.insert(code, vk).is_none(),
                    "kode {code} dipakai dua tombol"
                );
            }
        }
    }

    #[test]
    fn mouse_buttons() {
        assert_eq!(mouse_code(0), Some(0x110));
        assert_eq!(mouse_code(3), None);
    }
}
