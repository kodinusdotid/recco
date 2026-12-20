//! Pintasan keyboard perekaman: aksi, tombol bawaan, normalisasi, dan deteksi bentrok.
//!
//! Tombol disimpan dalam format akselerator GTK (`<Control><Shift>s`, `F12`). Normalisasi di sini cukup untuk
//! membandingkan dua tombol tanpa GTK: nama pengubah diseragamkan, urutannya diabaikan, huruf kecil/besar tidak
//! dibedakan.

/// Aksi yang dapat diberi pintasan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShortcutAction {
    /// Mulai merekam, atau hentikan bila sedang merekam.
    ToggleRecord,
    /// Jeda atau lanjutkan.
    Pause,
    /// Ambil screenshot.
    Screenshot,
}

impl ShortcutAction {
    /// Semua aksi, urutan tampilan.
    pub const ALL: [Self; 3] = [Self::ToggleRecord, Self::Pause, Self::Screenshot];

    /// ID konfigurasi (juga ID pintasan di portal).
    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Self::ToggleRecord => "toggle-record",
            Self::Pause => "pause",
            Self::Screenshot => "screenshot",
        }
    }

    /// Dari ID.
    #[must_use]
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|a| a.id() == id)
    }

    /// Nama untuk pengguna.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::ToggleRecord => recco_i18n::t!("core.shortcut.toggle_record"),
            Self::Pause => recco_i18n::t!("core.shortcut.pause"),
            Self::Screenshot => recco_i18n::t!("core.shortcut.screenshot"),
        }
    }

    /// Tombol bawaan.
    #[must_use]
    pub fn default_accel(self) -> &'static str {
        match self {
            Self::ToggleRecord => "F12",
            Self::Pause => "<Shift>F12",
            Self::Screenshot => "<Control><Shift>s",
        }
    }
}

/// Pintasan lain di Recco yang tidak boleh dipakai ulang (akselerator GTK, nama fungsinya).
#[must_use]
pub fn reserved() -> [(&'static str, &'static str); 10] {
    [
        ("<Control>q", recco_i18n::t!("core.reserved.quit")),
        ("<Control>d", recco_i18n::t!("core.reserved.diagnostics")),
        ("<Alt>1", recco_i18n::t!("core.reserved.home")),
        ("<Alt>2", recco_i18n::t!("core.reserved.general")),
        ("<Alt>3", recco_i18n::t!("core.reserved.video")),
        ("<Alt>4", recco_i18n::t!("core.reserved.audio")),
        ("<Alt>5", recco_i18n::t!("core.reserved.recording")),
        ("<Alt>6", recco_i18n::t!("core.reserved.output")),
        ("<Alt>7", recco_i18n::t!("core.reserved.about")),
        ("<Alt>8", recco_i18n::t!("core.reserved.report")),
    ]
}

/// Bentuk baku untuk perbandingan: pengubah terurut (`ctrl`, `shift`, `alt`, `super`) diikuti nama tombol
/// huruf kecil, dipisah `+`. `None` bila kosong atau tidak memuat tombol.
#[must_use]
pub fn normalize(accel: &str) -> Option<String> {
    let mut mods: Vec<&'static str> = Vec::new();
    let mut rest = accel.trim();
    while let Some(inner) = rest.strip_prefix('<') {
        let close = inner.find('>')?;
        let m = match inner[..close].to_ascii_lowercase().as_str() {
            "control" | "ctrl" | "primary" | "ctl" => "ctrl",
            "shift" | "shft" => "shift",
            "alt" | "mod1" => "alt",
            "super" | "meta" | "hyper" | "logo" => "super",
            _ => return None,
        };
        if !mods.contains(&m) {
            mods.push(m);
        }
        rest = &inner[close + 1..];
    }
    let key = rest.trim().to_ascii_lowercase();
    if key.is_empty() || key.contains(['<', '>']) {
        return None;
    }
    let order = ["ctrl", "shift", "alt", "super"];
    mods.sort_by_key(|m| order.iter().position(|o| o == m));
    let mut out = mods.join("+");
    if !out.is_empty() {
        out.push('+');
    }
    out.push_str(&key);
    Some(out)
}

/// Bentuk untuk portal GlobalShortcuts (spesifikasi XDG "shortcuts"), mis. `CTRL+SHIFT+s`, `SHIFT+F12`.
#[must_use]
pub fn to_portal_trigger(accel: &str) -> Option<String> {
    let n = normalize(accel)?;
    let mut parts: Vec<String> = n.split('+').map(str::to_owned).collect();
    let key = parts.pop()?;
    let mut out: Vec<String> = parts
        .into_iter()
        .map(|m| match m.as_str() {
            "super" => "LOGO".to_owned(),
            other => other.to_ascii_uppercase(),
        })
        .collect();
    // Tombol fungsi ditulis seperti nama keysym (F12), huruf tetap kecil.
    let key =
        if key.len() > 1 && key.starts_with('f') && key[1..].chars().all(|c| c.is_ascii_digit()) {
            key.to_ascii_uppercase()
        } else {
            key
        };
    out.push(key);
    Some(out.join("+"))
}

/// Teks pendek untuk pengguna, mis. `Ctrl+Shift+S`, `F12`.
#[must_use]
pub fn display(accel: &str) -> String {
    let Some(n) = normalize(accel) else {
        return recco_i18n::t!("core.shortcut.none").into();
    };
    n.split('+')
        .map(|p| match p {
            "ctrl" => "Ctrl".to_owned(),
            "shift" => "Shift".to_owned(),
            "alt" => "Alt".to_owned(),
            "super" => "Super".to_owned(),
            k if k.chars().count() == 1 => k.to_uppercase(),
            k => {
                let mut c = k.chars();
                c.next()
                    .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
                    .unwrap_or_default()
            }
        })
        .collect::<Vec<_>>()
        .join("+")
}

/// Apakah tombol tanpa pengubah ini mengganggu pengetikan biasa (huruf, angka, spasi, Enter, Esc...).
#[must_use]
pub fn needs_modifier(accel: &str) -> bool {
    let Some(n) = normalize(accel) else {
        return false;
    };
    if n.contains('+') {
        return false;
    }
    let is_function_key =
        n.len() > 1 && n.starts_with('f') && n[1..].chars().all(|c| c.is_ascii_digit());
    !is_function_key
}

/// Masalah satu tombol terhadap tombol lain dan pintasan Recco yang sudah ada.
#[must_use]
pub fn conflict(
    action: ShortcutAction,
    accel: &str,
    others: &[(ShortcutAction, String)],
) -> Option<String> {
    let n = normalize(accel)?;
    if needs_modifier(accel) {
        return Some(recco_i18n::tf!(
            "core.shortcut.needs_modifier",
            key = display(accel)
        ));
    }
    if let Some((_, what)) = reserved()
        .iter()
        .find(|(r, _)| normalize(r).as_deref() == Some(&n))
    {
        return Some(recco_i18n::tf!(
            "core.shortcut.taken",
            key = display(accel),
            what = what
        ));
    }
    others
        .iter()
        .find(|(a, other)| *a != action && normalize(other).as_deref() == Some(&n))
        .map(|(a, _)| {
            recco_i18n::tf!(
                "core.shortcut.taken",
                key = display(accel),
                what = a.label().to_lowercase()
            )
        })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn normalization_ignores_order_case_and_aliases() {
        assert_eq!(
            normalize("<Control><Shift>s").as_deref(),
            Some("ctrl+shift+s")
        );
        assert_eq!(
            normalize("<Shift><Primary>S"),
            normalize("<Control><Shift>s")
        );
        assert_eq!(normalize("<ctrl><ctrl>F12").as_deref(), Some("ctrl+f12"));
        assert_eq!(normalize("F12").as_deref(), Some("f12"));
        assert_eq!(normalize(""), None);
        assert_eq!(normalize("<Shift>"), None);
        assert_eq!(normalize("<Bogus>a"), None);
        assert_eq!(normalize("<Control"), None);
    }

    #[test]
    fn display_and_portal_forms() {
        assert_eq!(display("<Control><Shift>s"), "Ctrl+Shift+S");
        assert_eq!(display("<Shift>F12"), "Shift+F12");
        assert_eq!(display("<Alt>Print"), "Alt+Print");
        assert_eq!(display(""), "Tidak ada");
        assert_eq!(
            to_portal_trigger("<Control><Shift>s").as_deref(),
            Some("CTRL+SHIFT+s")
        );
        assert_eq!(
            to_portal_trigger("<Shift>f12").as_deref(),
            Some("SHIFT+F12")
        );
        assert_eq!(to_portal_trigger("<Super>r").as_deref(), Some("LOGO+r"));
    }

    #[test]
    fn defaults_are_valid_and_conflict_free() {
        let all: Vec<_> = ShortcutAction::ALL
            .iter()
            .map(|a| (*a, a.default_accel().to_owned()))
            .collect();
        for a in ShortcutAction::ALL {
            assert_eq!(conflict(a, a.default_accel(), &all), None, "{a:?}");
            assert_eq!(ShortcutAction::from_id(a.id()), Some(a));
        }
    }

    #[test]
    fn conflicts_are_detected_with_a_reason() {
        let all = vec![
            (ShortcutAction::ToggleRecord, "F12".to_owned()),
            (ShortcutAction::Pause, "<Shift>F12".to_owned()),
        ];
        let why = conflict(ShortcutAction::Screenshot, "<shift>f12", &all).unwrap();
        assert!(why.contains("Shift+F12") && why.contains("jeda"), "{why}");
        // Tombol sendiri tidak bentrok dengan dirinya.
        assert_eq!(conflict(ShortcutAction::Pause, "<Shift>F12", &all), None);
        assert!(
            conflict(ShortcutAction::Pause, "<Control>q", &all)
                .unwrap()
                .contains("Keluar")
        );
        assert!(conflict(ShortcutAction::Pause, "a", &all).is_some());
        assert!(conflict(ShortcutAction::Pause, "Escape", &all).is_some());
        assert_eq!(conflict(ShortcutAction::Pause, "F9", &all), None);
    }

    #[test]
    fn navigation_keys_one_to_eight_are_reserved() {
        for n in 1..=8 {
            let accel = format!("<Alt>{n}");
            assert!(
                conflict(ShortcutAction::Screenshot, &accel, &[]).is_some(),
                "{accel} belum dicadangkan"
            );
        }
        let why = conflict(ShortcutAction::Screenshot, "<alt>8", &[]).unwrap();
        assert!(why.contains("Laporkan masalah"), "{why}");
        assert_eq!(conflict(ShortcutAction::Screenshot, "<Alt>9", &[]), None);
    }
}
