//! Kode tombol virtual macOS (`kVK_*`, `HIToolbox/Events.h`) ke penomoran evdev yang dipakai overlay keystroke
//! (`recco_gst::keystroke_overlay::Input`). Murni tabel; diuji di semua OS.

/// Bit pengubah `CGEventFlags` (`CGEventTypes.h`).
pub const FLAG_SHIFT: u64 = 0x0002_0000;
/// Control.
pub const FLAG_CONTROL: u64 = 0x0004_0000;
/// Option.
pub const FLAG_OPTION: u64 = 0x0008_0000;
/// Command.
pub const FLAG_COMMAND: u64 = 0x0010_0000;
/// Caps Lock.
pub const FLAG_CAPS: u64 = 0x0001_0000;
/// Empat pengubah yang dipakai pintasan.
pub const FLAG_MODIFIERS: u64 = FLAG_SHIFT | FLAG_CONTROL | FLAG_OPTION | FLAG_COMMAND;

/// `(kVK, evdev)`.
const TABLE: &[(u16, u16)] = &[
    (0x00, 30),  // A
    (0x0B, 48),  // B
    (0x08, 46),  // C
    (0x02, 32),  // D
    (0x0E, 18),  // E
    (0x03, 33),  // F
    (0x05, 34),  // G
    (0x04, 35),  // H
    (0x22, 23),  // I
    (0x26, 36),  // J
    (0x28, 37),  // K
    (0x25, 38),  // L
    (0x2E, 50),  // M
    (0x2D, 49),  // N
    (0x1F, 24),  // O
    (0x23, 25),  // P
    (0x0C, 16),  // Q
    (0x0F, 19),  // R
    (0x01, 31),  // S
    (0x11, 20),  // T
    (0x20, 22),  // U
    (0x09, 47),  // V
    (0x0D, 17),  // W
    (0x07, 45),  // X
    (0x10, 21),  // Y
    (0x06, 44),  // Z
    (0x12, 2),   // 1
    (0x13, 3),   // 2
    (0x14, 4),   // 3
    (0x15, 5),   // 4
    (0x17, 6),   // 5
    (0x16, 7),   // 6
    (0x1A, 8),   // 7
    (0x1C, 9),   // 8
    (0x19, 10),  // 9
    (0x1D, 11),  // 0
    (0x7A, 59),  // F1
    (0x78, 60),  // F2
    (0x63, 61),  // F3
    (0x76, 62),  // F4
    (0x60, 63),  // F5
    (0x61, 64),  // F6
    (0x62, 65),  // F7
    (0x64, 66),  // F8
    (0x65, 67),  // F9
    (0x6D, 68),  // F10
    (0x67, 87),  // F11
    (0x6F, 88),  // F12
    (0x33, 14),  // Delete (Backspace)
    (0x30, 15),  // Tab
    (0x24, 28),  // Return
    (0x39, 58),  // Caps Lock
    (0x35, 1),   // Escape
    (0x31, 57),  // Space
    (0x74, 104), // Page Up
    (0x79, 109), // Page Down
    (0x77, 107), // End
    (0x73, 102), // Home
    (0x7B, 105), // Left
    (0x7E, 103), // Up
    (0x7C, 106), // Right
    (0x7D, 108), // Down
    (0x75, 111), // Forward Delete
    (0x37, 125), // Command
    (0x36, 126), // Right Command
    (0x38, 42),  // Shift
    (0x3C, 54),  // Right Shift
    (0x3B, 29),  // Control
    (0x3E, 97),  // Right Control
    (0x3A, 56),  // Option
    (0x3D, 100), // Right Option
    (0x29, 39),  // ;
    (0x18, 13),  // =
    (0x2B, 51),  // ,
    (0x1B, 12),  // -
    (0x2F, 52),  // .
    (0x2C, 53),  // /
    (0x32, 41),  // `
    (0x21, 26),  // [
    (0x2A, 43),  // \
    (0x1E, 27),  // ]
    (0x27, 40),  // '
];

/// Kode evdev untuk `kvk`, atau `None` bila tombol tidak dikenal overlay.
#[must_use]
pub fn evdev_code(kvk: u16) -> Option<u16> {
    TABLE.iter().find(|(k, _)| *k == kvk).map(|(_, e)| *e)
}

/// Kebalikan [`evdev_code`] (untuk pintasan).
#[must_use]
pub fn kvk_for_evdev(code: u16) -> Option<u16> {
    TABLE.iter().find(|(_, e)| *e == code).map(|(k, _)| *k)
}

/// Bit `CGEventFlags` milik tombol pengubah `kvk`; dipakai untuk membedakan tekan/lepas pada `kCGEventFlagsChanged`.
#[must_use]
pub fn modifier_flag(kvk: u16) -> Option<u64> {
    Some(match kvk {
        0x38 | 0x3C => FLAG_SHIFT,
        0x3B | 0x3E => FLAG_CONTROL,
        0x3A | 0x3D => FLAG_OPTION,
        0x37 | 0x36 => FLAG_COMMAND,
        0x39 => FLAG_CAPS,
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
    fn table_has_no_duplicates_either_way() {
        let mut k = std::collections::HashSet::new();
        let mut e = std::collections::HashSet::new();
        for (a, b) in TABLE {
            assert!(k.insert(a), "kVK {a:#x}");
            assert!(e.insert(b), "evdev {b}");
        }
    }

    #[test]
    fn common_keys_map_to_evdev() {
        assert_eq!(evdev_code(0x00), Some(30)); // A = KEY_A
        assert_eq!(evdev_code(0x6F), Some(88)); // F12 = KEY_F12
        assert_eq!(evdev_code(0x38), Some(42)); // Shift = KEY_LEFTSHIFT
        assert_eq!(kvk_for_evdev(88), Some(0x6F));
        assert_eq!(modifier_flag(0x3C), Some(FLAG_SHIFT));
        assert_eq!(modifier_flag(0x00), None);
    }
}
