//! Pintasan global: tombol format spesifikasi XDG ("SHIFT+F12", "CTRL+SHIFT+s", "LOGO+r") ke pengubah
//! `CGEventFlags` dan kode `kVK_*` yang dicocokkan di `CGEventTap`. Murni; diuji di semua OS.

use crate::keymap::{
    FLAG_COMMAND, FLAG_CONTROL, FLAG_MODIFIERS, FLAG_OPTION, FLAG_SHIFT, kvk_for_evdev,
};

/// Hasil penguraian.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Parsed {
    /// Gabungan `FLAG_*` (hanya empat pengubah pintasan).
    pub flags: u64,
    /// Kode `kVK_*`.
    pub kvk: u16,
}

impl Parsed {
    /// Apakah tekanan `kvk` dengan `flags` (nilai mentah `CGEventGetFlags`) cocok.
    #[must_use]
    pub fn matches(self, kvk: u16, flags: u64) -> bool {
        self.kvk == kvk && flags & FLAG_MODIFIERS == self.flags
    }
}

/// Uraikan `trigger`. `None` bila tombol utamanya tidak dikenal atau tidak ada.
#[must_use]
pub fn parse(trigger: &str) -> Option<Parsed> {
    let mut flags = 0;
    let mut kvk = None;
    for part in trigger.split('+').map(str::trim).filter(|p| !p.is_empty()) {
        match part.to_ascii_uppercase().as_str() {
            "CTRL" | "CONTROL" => flags |= FLAG_CONTROL,
            "SHIFT" => flags |= FLAG_SHIFT,
            "ALT" | "OPTION" => flags |= FLAG_OPTION,
            "LOGO" | "SUPER" | "META" | "CMD" | "COMMAND" => flags |= FLAG_COMMAND,
            _ => {
                if kvk.is_some() {
                    return None;
                }
                kvk = Some(kvk_for_evdev(evdev_for_name(part)?)?);
            }
        }
    }
    Some(Parsed { flags, kvk: kvk? })
}

/// Kode evdev untuk nama keysym (huruf, angka, F1..F12, dan beberapa nama khusus).
fn evdev_for_name(name: &str) -> Option<u16> {
    const LETTERS: [u16; 26] = [
        30, 48, 46, 32, 18, 33, 34, 35, 23, 36, 37, 38, 50, 49, 24, 25, 16, 19, 31, 20, 22, 47, 17,
        45, 21, 44,
    ];
    const DIGITS: [u16; 10] = [11, 2, 3, 4, 5, 6, 7, 8, 9, 10];
    let mut chars = name.chars();
    if let (Some(c), None) = (chars.next(), chars.next()) {
        let c = c.to_ascii_uppercase();
        if c.is_ascii_uppercase() {
            return LETTERS.get(usize::from(c as u8 - b'A')).copied();
        }
        if c.is_ascii_digit() {
            return DIGITS.get(usize::from(c as u8 - b'0')).copied();
        }
    }
    let upper = name.to_ascii_uppercase();
    if let Some(n) = upper.strip_prefix('F').and_then(|n| n.parse::<u16>().ok()) {
        return match n {
            1..=10 => Some(58 + n),
            11 => Some(87),
            12 => Some(88),
            _ => None,
        };
    }
    Some(match upper.as_str() {
        "SPACE" => 57,
        "RETURN" | "ENTER" => 28,
        "ESCAPE" => 1,
        "TAB" => 15,
        "BACKSPACE" => 14,
        "DELETE" => 111,
        "HOME" => 102,
        "END" => 107,
        "PAGE_UP" | "PRIOR" => 104,
        "PAGE_DOWN" | "NEXT" => 109,
        "LEFT" => 105,
        "RIGHT" => 106,
        "UP" => 103,
        "DOWN" => 108,
        "COMMA" => 51,
        "PERIOD" => 52,
        "MINUS" => 12,
        "EQUAL" => 13,
        "SLASH" => 53,
        _ => return None,
    })
}

/// Teks tampilan, mis. "Shift+F12".
#[must_use]
pub fn describe(trigger: &str) -> String {
    trigger
        .split('+')
        .map(|p| match p.to_ascii_uppercase().as_str() {
            "CTRL" | "CONTROL" => "Control".to_owned(),
            "SHIFT" => "Shift".to_owned(),
            "ALT" | "OPTION" => "Option".to_owned(),
            "LOGO" | "SUPER" | "META" | "CMD" | "COMMAND" => "Command".to_owned(),
            _ if p.chars().count() == 1 => p.to_ascii_uppercase(),
            _ => p.to_owned(),
        })
        .collect::<Vec<_>>()
        .join("+")
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn default_recco_shortcuts_parse() {
        assert_eq!(
            parse("F12"),
            Some(Parsed {
                flags: 0,
                kvk: 0x6F
            })
        );
        assert_eq!(
            parse("SHIFT+F12"),
            Some(Parsed {
                flags: FLAG_SHIFT,
                kvk: 0x6F
            })
        );
        assert_eq!(
            parse("CTRL+SHIFT+s"),
            Some(Parsed {
                flags: FLAG_CONTROL | FLAG_SHIFT,
                kvk: 0x01
            })
        );
        assert_eq!(parse("LOGO+r").map(|p| p.flags), Some(FLAG_COMMAND));
        assert_eq!(parse("Print"), None, "tidak ada tombol Print di Mac");
        assert_eq!(parse("SHIFT+"), None);
        assert_eq!(parse("a+b"), None);
    }

    #[test]
    fn caps_lock_does_not_break_a_match() {
        let p = parse("SHIFT+F12").unwrap();
        assert!(p.matches(0x6F, FLAG_SHIFT | crate::keymap::FLAG_CAPS | 0x100));
        assert!(!p.matches(0x6F, FLAG_SHIFT | FLAG_COMMAND));
        assert!(!p.matches(0x6F, 0));
    }

    #[test]
    fn descriptions_use_mac_names() {
        assert_eq!(describe("CTRL+SHIFT+s"), "Control+Shift+S");
        assert_eq!(describe("LOGO+F9"), "Command+F9");
    }
}
