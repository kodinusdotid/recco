//! Pintasan global: terjemahan tombol format spesifikasi XDG ("SHIFT+F12", "CTRL+ALT+R") ke pasangan pengubah dan
//! kode tombol virtual untuk `RegisterHotKey`. Murni; diuji di semua OS.

/// `MOD_ALT`, `MOD_CONTROL`, `MOD_SHIFT`, `MOD_WIN` (`WinUser.h`).
const MOD_ALT: u32 = 0x1;
const MOD_CONTROL: u32 = 0x2;
const MOD_SHIFT: u32 = 0x4;
const MOD_WIN: u32 = 0x8;
/// Tanpa pengulangan saat tombol ditahan.
pub const MOD_NOREPEAT: u32 = 0x4000;

/// Hasil penguraian: pengubah (tanpa `MOD_NOREPEAT`) dan kode tombol virtual.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Parsed {
    /// Gabungan `MOD_*`.
    pub modifiers: u32,
    /// Kode `VK_*`.
    pub vk: u32,
}

/// Uraikan `trigger`. `None` bila tombol utamanya tidak dikenal atau tidak ada.
#[must_use]
pub fn parse(trigger: &str) -> Option<Parsed> {
    let mut modifiers = 0;
    let mut vk = None;
    for part in trigger.split('+').map(str::trim).filter(|p| !p.is_empty()) {
        match part.to_ascii_uppercase().as_str() {
            "CTRL" | "CONTROL" => modifiers |= MOD_CONTROL,
            "SHIFT" => modifiers |= MOD_SHIFT,
            "ALT" => modifiers |= MOD_ALT,
            "SUPER" | "LOGO" | "WIN" | "META" => modifiers |= MOD_WIN,
            key => {
                if vk.is_some() {
                    return None;
                }
                vk = Some(key_code(key)?);
            }
        }
    }
    Some(Parsed { modifiers, vk: vk? })
}

/// Kode `VK_*` untuk nama tombol huruf besar.
fn key_code(key: &str) -> Option<u32> {
    let mut chars = key.chars();
    let first = chars.next()?;
    if chars.clone().next().is_none() && first.is_ascii_alphanumeric() {
        // VK_A..VK_Z dan VK_0..VK_9 sama dengan kode ASCII huruf besar dan angka.
        return Some(u32::from(first));
    }
    if let Some(n) = key.strip_prefix('F').and_then(|n| n.parse::<u32>().ok()) {
        return (1..=24).contains(&n).then(|| 0x70 + n - 1);
    }
    Some(match key {
        "SPACE" => 0x20,
        "RETURN" | "ENTER" => 0x0D,
        "ESCAPE" | "ESC" => 0x1B,
        "TAB" => 0x09,
        "BACKSPACE" => 0x08,
        "INSERT" => 0x2D,
        "DELETE" => 0x2E,
        "HOME" => 0x24,
        "END" => 0x23,
        "PRIOR" | "PAGEUP" => 0x21,
        "NEXT" | "PAGEDOWN" => 0x22,
        "LEFT" => 0x25,
        "UP" => 0x26,
        "RIGHT" => 0x27,
        "DOWN" => 0x28,
        _ => return None,
    })
}

/// Teks tombol yang berlaku untuk ditampilkan, mis. `CTRL+SHIFT+R`, dari hasil uraian.
#[must_use]
pub fn describe(p: Parsed) -> String {
    let mut out = Vec::new();
    if p.modifiers & MOD_CONTROL != 0 {
        out.push("CTRL".to_owned());
    }
    if p.modifiers & MOD_ALT != 0 {
        out.push("ALT".to_owned());
    }
    if p.modifiers & MOD_SHIFT != 0 {
        out.push("SHIFT".to_owned());
    }
    if p.modifiers & MOD_WIN != 0 {
        out.push("SUPER".to_owned());
    }
    out.push(match p.vk {
        0x30..=0x39 | 0x41..=0x5A => char::from_u32(p.vk).map_or_else(String::new, String::from),
        0x70..=0x87 => format!("F{}", p.vk - 0x70 + 1),
        0x20 => "SPACE".to_owned(),
        v => format!("VK{v:02X}"),
    });
    out.join("+")
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn parses_xdg_triggers() {
        assert_eq!(
            parse("SHIFT+F12"),
            Some(Parsed {
                modifiers: MOD_SHIFT,
                vk: 0x7B
            })
        );
        assert_eq!(
            parse("ctrl+alt+r"),
            Some(Parsed {
                modifiers: MOD_CONTROL | MOD_ALT,
                vk: u32::from(b'R')
            })
        );
        assert_eq!(parse("SUPER+Space").map(|p| p.vk), Some(0x20));
    }

    #[test]
    fn rejects_unusable_triggers() {
        assert_eq!(parse(""), None);
        assert_eq!(parse("CTRL+"), None);
        assert_eq!(parse("CTRL+F99"), None);
        assert_eq!(parse("A+B"), None);
        assert_eq!(parse("CTRL+Nonsense"), None);
    }

    #[test]
    fn describe_round_trips() {
        for t in ["CTRL+SHIFT+R", "ALT+F9", "CTRL+1", "SUPER+SPACE"] {
            let p = parse(t).unwrap();
            assert_eq!(parse(&describe(p)), Some(p), "{t}");
        }
    }
}
