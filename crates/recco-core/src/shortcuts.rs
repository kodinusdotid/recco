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
    out.push(keysym_name(&key));
    Some(out.join("+"))
}

/// Nama keysym XKB untuk tombol yang sudah dinormalkan (huruf kecil). Nama keysym peka huruf besar-kecil: huruf
/// tetap kecil (`s`), tombol fungsi `F12`, tombol bernama memakai ejaan keysym (`Print`, `Page_Up`); nama tanda
/// baca memang huruf kecil (`comma`, `period`, `space`).
fn keysym_name(key: &str) -> String {
    if key.len() > 1 && key.starts_with('f') && key[1..].chars().all(|c| c.is_ascii_digit()) {
        return key.to_ascii_uppercase();
    }
    const NAMED: [&str; 18] = [
        "Print",
        "Return",
        "Escape",
        "Tab",
        "BackSpace",
        "Delete",
        "Insert",
        "Home",
        "End",
        "Page_Up",
        "Page_Down",
        "Pause",
        "Scroll_Lock",
        "Menu",
        "Left",
        "Right",
        "Up",
        "Down",
    ];
    NAMED
        .iter()
        .find(|n| n.eq_ignore_ascii_case(key))
        .map_or_else(|| key.to_owned(), |n| (*n).to_owned())
}

/// Mode pintasan di luar jendela (`recording.global_shortcuts`, ADR-0005).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GlobalMode {
    /// Minta portal bila ada; bila tidak ada, diam (hanya status di halaman Pintasan).
    #[default]
    Auto,
    /// Minta portal dan tampilkan kegagalannya.
    On,
    /// Hanya dalam jendela.
    Off,
}

impl GlobalMode {
    /// Urutan tampilan.
    pub const ALL: [Self; 3] = [Self::Auto, Self::On, Self::Off];

    /// ID konfigurasi.
    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::On => "on",
            Self::Off => "off",
        }
    }

    /// Dari ID; nilai tak dikenal = `Auto`.
    #[must_use]
    pub fn from_id(id: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|m| m.id() == id)
            .unwrap_or_default()
    }
}

/// Jawaban ajakan sebelum dialog sistem pertama (`recording.global_shortcuts_onboarding`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Onboarding {
    /// Belum dijawab: tampilkan ajakan, jangan minta portal.
    #[default]
    Pending,
    /// Disetujui: minta portal tiap Recco dibuka.
    Accepted,
    /// Nanti: ajakan hanya di halaman Pintasan.
    Later,
}

impl Onboarding {
    /// ID konfigurasi.
    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Accepted => "accepted",
            Self::Later => "later",
        }
    }

    /// Dari ID; nilai tak dikenal = `Pending`.
    #[must_use]
    pub fn from_id(id: &str) -> Self {
        [Self::Pending, Self::Accepted, Self::Later]
            .into_iter()
            .find(|o| o.id() == id)
            .unwrap_or_default()
    }
}

/// Apakah portal boleh diminta: pintasan hidup, mode bukan `Off`, dan ajakan sudah disetujui. Dialog sistem tidak
/// pernah muncul sebelum pengguna menekan Lanjutkan (atau memilih Hidup sendiri).
#[must_use]
pub fn should_request(enabled: bool, mode: GlobalMode, onboarding: Onboarding) -> bool {
    enabled && mode != GlobalMode::Off && onboarding == Onboarding::Accepted
}

/// Apakah ajakan ditampilkan di Beranda.
#[must_use]
pub fn show_onboarding(enabled: bool, mode: GlobalMode, onboarding: Onboarding) -> bool {
    enabled && mode != GlobalMode::Off && onboarding == Onboarding::Pending
}

/// Apakah kegagalan portal ditampilkan sebagai toast. `Auto` diam bila portal tidak ada atau gagal; statusnya tetap
/// terlihat di halaman Pintasan.
#[must_use]
pub fn announce_failure(mode: GlobalMode) -> bool {
    mode == GlobalMode::On
}

/// Asal tombol yang berlaku untuk satu aksi.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EffectiveKey {
    /// Dipegang sistem (berlaku di luar jendela); teks dari sistem.
    System(String),
    /// Akselerator jendela saja (tombol konfigurasi Recco, bentuk GTK).
    Window(String),
    /// Tanpa pintasan.
    None,
}

/// Tombol efektif (ADR-0005 §2.5): tombol sistem bila tidak kosong, selain itu tombol Recco sebagai akselerator
/// jendela, selain itu tanpa pintasan.
#[must_use]
pub fn effective_key(system: Option<&str>, local: Option<&str>) -> EffectiveKey {
    match (system.map(str::trim).filter(|s| !s.is_empty()), local) {
        (Some(s), _) => EffectiveKey::System(s.to_owned()),
        (None, Some(l)) if normalize(l).is_some() => EffectiveKey::Window(l.to_owned()),
        _ => EffectiveKey::None,
    }
}

/// Penahan picu ganda per aksi: aktivasi kedua dalam `window_ms` setelah yang diterima diabaikan.
#[derive(Debug, Clone)]
pub struct Debounce {
    window_ms: u64,
    last: Vec<(String, u64)>,
}

impl Debounce {
    /// Jendela bawaan untuk pintasan global.
    pub const DEFAULT_MS: u64 = 300;

    /// Penahan baru.
    #[must_use]
    pub fn new(window_ms: u64) -> Self {
        Self {
            window_ms,
            last: Vec::new(),
        }
    }

    /// `true` bila aktivasi `id` pada `now_ms` diteruskan.
    pub fn accept(&mut self, id: &str, now_ms: u64) -> bool {
        match self.last.iter_mut().find(|(i, _)| i == id) {
            Some((_, t)) if now_ms.saturating_sub(*t) < self.window_ms => false,
            Some((_, t)) => {
                *t = now_ms;
                true
            }
            None => {
                self.last.push((id.to_owned(), now_ms));
                true
            }
        }
    }
}

/// Status sesi pintasan di luar jendela.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum GlobalState {
    /// Tidak diminta (mati, atau menunggu ajakan).
    #[default]
    Off,
    /// Menunggu sistem (dialog persetujuan, atau pengikatan ulang).
    Requesting,
    /// Aktif; `(id aksi, tombol menurut sistem)`.
    Active(Vec<(String, String)>),
    /// Sesi berakhir sendiri (mis. layanan portal dimulai ulang); dapat dicoba lagi.
    Disconnected(String),
    /// Gagal atau ditolak; dapat dicoba lagi.
    Failed(String),
}

/// Kejadian yang mengubah [`GlobalState`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GlobalInput {
    /// Sesi diminta (baru, coba lagi, atau pengikatan ulang).
    Request,
    /// Sistem melaporkan tombol yang berlaku.
    Bound(Vec<(String, String)>),
    /// Sesi berakhir sendiri.
    Ended(String),
    /// Gagal atau ditolak.
    Failed(String),
    /// Pintasan global dimatikan.
    Disable,
}

impl GlobalState {
    /// Status berikutnya.
    #[must_use]
    pub fn next(&self, input: GlobalInput) -> Self {
        match input {
            GlobalInput::Disable => Self::Off,
            GlobalInput::Request => Self::Requesting,
            GlobalInput::Bound(list) => Self::Active(list),
            // Akhir sesi setelah dimatikan tidak menghidupkan status lagi.
            GlobalInput::Ended(m) if *self != Self::Off => Self::Disconnected(m),
            GlobalInput::Failed(m) if *self != Self::Off => Self::Failed(m),
            GlobalInput::Ended(_) | GlobalInput::Failed(_) => Self::Off,
        }
    }

    /// Tombol **Coba lagi** ditampilkan.
    #[must_use]
    pub fn can_retry(&self) -> bool {
        matches!(self, Self::Disconnected(_) | Self::Failed(_))
    }

    /// Tombol yang dipegang sistem untuk aksi `id`, bila aktif dan tidak kosong.
    #[must_use]
    pub fn held(&self, id: &str) -> Option<&str> {
        match self {
            Self::Active(list) => list
                .iter()
                .find(|(i, t)| i == id && !t.trim().is_empty())
                .map(|(_, t)| t.as_str()),
            _ => None,
        }
    }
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

    #[test]
    fn portal_triggers_follow_xdg_keysym_names() {
        for (accel, want) in [
            ("F12", "F12"),
            ("<Shift>F12", "SHIFT+F12"),
            ("<Control><Shift>s", "CTRL+SHIFT+s"),
            ("<Shift><Control>S", "CTRL+SHIFT+s"),
            ("<Super>r", "LOGO+r"),
            ("Print", "Print"),
            ("<Alt>print", "ALT+Print"),
            ("<Control>1", "CTRL+1"),
            ("<Control>comma", "CTRL+comma"),
            ("<Control>Page_Up", "CTRL+Page_Up"),
            ("<Primary>space", "CTRL+space"),
        ] {
            assert_eq!(to_portal_trigger(accel).as_deref(), Some(want), "{accel}");
        }
        assert_eq!(to_portal_trigger(""), None);
    }

    #[test]
    fn global_mode_and_onboarding_decide_requests() {
        use GlobalMode::{Auto, Off, On};
        use Onboarding::{Accepted, Later, Pending};
        assert_eq!(GlobalMode::from_id("x"), Auto);
        assert_eq!(Onboarding::from_id("x"), Pending);
        for m in GlobalMode::ALL {
            assert_eq!(GlobalMode::from_id(m.id()), m);
        }
        // Tanpa persetujuan, portal tidak pernah diminta; ajakan tampil hanya saat menunggu jawaban.
        assert!(!should_request(true, Auto, Pending));
        assert!(show_onboarding(true, Auto, Pending));
        assert!(should_request(true, Auto, Accepted));
        assert!(should_request(true, On, Accepted));
        assert!(!should_request(true, Off, Accepted));
        assert!(!should_request(false, On, Accepted));
        assert!(!show_onboarding(true, Auto, Later));
        assert!(!show_onboarding(true, Off, Pending));
        assert!(!show_onboarding(false, Auto, Pending));
        assert!(announce_failure(On) && !announce_failure(Auto));
    }

    #[test]
    fn effective_key_prefers_the_system() {
        assert_eq!(
            effective_key(Some("Shift+F10"), Some("F12")),
            EffectiveKey::System("Shift+F10".into())
        );
        assert_eq!(
            effective_key(Some("  "), Some("F12")),
            EffectiveKey::Window("F12".into())
        );
        assert_eq!(
            effective_key(None, Some("F12")),
            EffectiveKey::Window("F12".into())
        );
        assert_eq!(effective_key(Some(""), None), EffectiveKey::None);
        assert_eq!(effective_key(None, Some("")), EffectiveKey::None);
    }

    #[test]
    fn debounce_drops_the_second_signal_of_one_press() {
        let mut d = Debounce::new(Debounce::DEFAULT_MS);
        assert!(d.accept("toggle-record", 1000));
        assert!(!d.accept("toggle-record", 1100), "dua sinyal satu tekanan");
        assert!(d.accept("pause", 1100), "aksi lain tidak tertahan");
        assert!(d.accept("toggle-record", 1400));
        assert!(!d.accept("toggle-record", 1400));
    }

    #[test]
    fn session_states_follow_the_lifecycle() {
        let list = vec![("toggle-record".to_owned(), "F12".to_owned())];
        let mut st = GlobalState::Off;
        st = st.next(GlobalInput::Request);
        assert_eq!(st, GlobalState::Requesting);
        st = st.next(GlobalInput::Bound(list.clone()));
        assert_eq!(st.held("toggle-record"), Some("F12"));
        assert_eq!(st.held("pause"), None);
        st = st.next(GlobalInput::Ended("portal berhenti".into()));
        assert!(matches!(st, GlobalState::Disconnected(_)) && st.can_retry());
        assert_eq!(st.held("toggle-record"), None);
        st = st.next(GlobalInput::Request);
        st = st.next(GlobalInput::Bound(list));
        assert!(matches!(st, GlobalState::Active(_)));
        st = st.next(GlobalInput::Failed("ditolak".into()));
        assert!(st.can_retry());
        st = st.next(GlobalInput::Disable);
        assert_eq!(st, GlobalState::Off);
        // Akhir sesi lama yang tiba setelah dimatikan tidak memunculkan Terputus.
        assert_eq!(st.next(GlobalInput::Ended("x".into())), GlobalState::Off);
    }
}
