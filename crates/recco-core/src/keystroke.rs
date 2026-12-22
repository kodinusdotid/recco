//! Keystroke di video: label tombol, penggabungan kombinasi, ketikan yang terkumpul menjadi kata, riwayat pendek yang
//! memudar, dan posisi overlay di dalam area rekaman. Tanpa I/O: masukan berupa kode tombol Linux (evdev, `linux/input-event-codes.h`) dan waktu dalam
//! milidetik dari jam monoton. Tidak ada yang disimpan di luar memori.

use recco_i18n::t;
use std::collections::VecDeque;

/// Tombol kiri tetikus.
pub const BTN_LEFT: u16 = 0x110;
/// Tombol kanan tetikus.
pub const BTN_RIGHT: u16 = 0x111;
/// Tombol tengah tetikus.
pub const BTN_MIDDLE: u16 = 0x112;

/// Lama memudar setelah waktu tampil habis.
pub const FADE_MS: u64 = 300;
/// Panjang teks ketikan yang tampil; bagian awal yang lebih panjang diganti "…".
pub const TYPED_MAX_CHARS: usize = 32;
/// Batas sebuah tampilan dianggap masih ditekan. Melindungi dari pelepasan tombol yang tidak pernah terbaca (mis.
/// tombol sudah ditekan sebelum perekaman dimulai), agar tampilan tidak tertahan selamanya.
const LIVE_MAX_MS: u64 = 5_000;

/// Status tombol dari evdev (nilai 0, 1, 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyState {
    /// Dilepas.
    Released,
    /// Ditekan.
    Pressed,
    /// Pengulangan otomatis saat ditahan.
    Repeated,
}

impl KeyState {
    /// Dari nilai `input_event.value` untuk `EV_KEY`.
    #[must_use]
    pub fn from_value(v: i32) -> Option<Self> {
        match v {
            0 => Some(Self::Released),
            1 => Some(Self::Pressed),
            2 => Some(Self::Repeated),
            _ => None,
        }
    }
}

/// Pengubah, dalam urutan tampil.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Modifier {
    Ctrl,
    Shift,
    Alt,
    Super,
}

impl Modifier {
    fn of(code: u16) -> Option<Self> {
        match code {
            29 | 97 => Some(Self::Ctrl),
            42 | 54 => Some(Self::Shift),
            56 | 100 => Some(Self::Alt),
            125 | 126 => Some(Self::Super),
            _ => None,
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::Ctrl => "Ctrl",
            Self::Shift => "Shift",
            Self::Alt => "Alt",
            Self::Super => "Super",
        }
    }
}

/// Label keycap untuk kode tombol, atau `None` bila tombol tidak ditampilkan. Label huruf mengikuti posisi tombol
/// pada tata letak QWERTY (evdev melaporkan tombol fisik, bukan karakter).
#[must_use]
pub fn key_label(code: u16) -> Option<&'static str> {
    if let Some(m) = Modifier::of(code) {
        return Some(m.label());
    }
    const LETTERS: [(u16, &str); 26] = [
        (30, "A"),
        (48, "B"),
        (46, "C"),
        (32, "D"),
        (18, "E"),
        (33, "F"),
        (34, "G"),
        (35, "H"),
        (23, "I"),
        (36, "J"),
        (37, "K"),
        (38, "L"),
        (50, "M"),
        (49, "N"),
        (24, "O"),
        (25, "P"),
        (16, "Q"),
        (19, "R"),
        (31, "S"),
        (20, "T"),
        (22, "U"),
        (47, "V"),
        (17, "W"),
        (45, "X"),
        (21, "Y"),
        (44, "Z"),
    ];
    if let Some((_, l)) = LETTERS.iter().find(|(c, _)| *c == code) {
        return Some(l);
    }
    const DIGITS: [&str; 10] = ["1", "2", "3", "4", "5", "6", "7", "8", "9", "0"];
    if (2..=11).contains(&code) {
        return DIGITS.get(usize::from(code - 2)).copied();
    }
    const F1_10: [&str; 10] = ["F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10"];
    if (59..=68).contains(&code) {
        return F1_10.get(usize::from(code - 59)).copied();
    }
    Some(match code {
        87 => "F11",
        88 => "F12",
        1 => "Esc",
        14 => "Backspace",
        15 => "Tab",
        28 | 96 => "Enter",
        57 => "Space",
        58 => "Caps Lock",
        12 => "-",
        13 => "=",
        26 => "[",
        27 => "]",
        39 => ";",
        40 => "'",
        41 => "`",
        43 => "\\",
        51 => ",",
        52 => ".",
        53 => "/",
        103 => "↑",
        108 => "↓",
        105 => "←",
        106 => "→",
        102 => "Home",
        107 => "End",
        104 => "PgUp",
        109 => "PgDn",
        110 => "Ins",
        111 => "Del",
        99 => "PrtSc",
        119 => "Pause",
        127 => "Menu",
        69 => "Num Lock",
        70 => "Scroll Lock",
        71 => "Num 7",
        72 => "Num 8",
        73 => "Num 9",
        74 => "Num -",
        75 => "Num 4",
        76 => "Num 5",
        77 => "Num 6",
        78 => "Num +",
        79 => "Num 1",
        80 => "Num 2",
        81 => "Num 3",
        82 => "Num 0",
        83 => "Num .",
        98 => "Num /",
        55 => "Num *",
        BTN_LEFT => t!("core.key.click_left"),
        BTN_RIGHT => t!("core.key.click_right"),
        BTN_MIDDLE => t!("core.key.click_middle"),
        _ => return None,
    })
}

/// Karakter yang dihasilkan tombol saat mengetik, (tanpa Shift, dengan Shift), mengikuti tata letak US. `None` untuk
/// tombol yang bukan karakter (Enter, panah, F1, ...); tombol itu tetap tampil sebagai keycap. Caps Lock tidak
/// diperhitungkan karena statusnya sebelum perekaman tidak diketahui.
#[must_use]
pub fn typed_char(code: u16) -> Option<(char, char)> {
    if let Some(l) =
        key_label(code).filter(|l| l.len() == 1 && l.as_bytes()[0].is_ascii_uppercase())
    {
        let c = char::from(l.as_bytes()[0]);
        return Some((c.to_ascii_lowercase(), c));
    }
    const DIGITS: [(char, char); 10] = [
        ('1', '!'),
        ('2', '@'),
        ('3', '#'),
        ('4', '$'),
        ('5', '%'),
        ('6', '^'),
        ('7', '&'),
        ('8', '*'),
        ('9', '('),
        ('0', ')'),
    ];
    if (2..=11).contains(&code) {
        return DIGITS.get(usize::from(code - 2)).copied();
    }
    Some(match code {
        57 => (' ', ' '),
        12 => ('-', '_'),
        13 => ('=', '+'),
        26 => ('[', '{'),
        27 => (']', '}'),
        39 => (';', ':'),
        40 => ('\'', '"'),
        41 => ('`', '~'),
        43 => ('\\', '|'),
        51 => (',', '<'),
        52 => ('.', '>'),
        53 => ('/', '?'),
        _ => return None,
    })
}

/// Tombol Backspace.
const BACKSPACE: u16 = 14;

/// Posisi overlay di area rekaman: sembilan titik jangkar, atau jarak bebas dari tepi kiri dan atas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Anchor {
    /// Kiri atas.
    TopLeft,
    /// Tengah atas.
    TopCenter,
    /// Kanan atas.
    TopRight,
    /// Kiri tengah.
    MiddleLeft,
    /// Tengah.
    Center,
    /// Kanan tengah.
    MiddleRight,
    /// Kiri bawah.
    BottomLeft,
    /// Tengah bawah (bawaan).
    #[default]
    BottomCenter,
    /// Kanan bawah.
    BottomRight,
    /// Jarak dari tepi kiri dan atas, lihat [`KeystrokeStyle::offset`].
    Custom,
}

impl Anchor {
    /// Semua pilihan, dalam urutan tampil.
    pub const ALL: [Self; 10] = [
        Self::TopLeft,
        Self::TopCenter,
        Self::TopRight,
        Self::MiddleLeft,
        Self::Center,
        Self::MiddleRight,
        Self::BottomLeft,
        Self::BottomCenter,
        Self::BottomRight,
        Self::Custom,
    ];

    /// ID di konfigurasi.
    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Self::TopLeft => "top-left",
            Self::TopCenter => "top-center",
            Self::TopRight => "top-right",
            Self::MiddleLeft => "middle-left",
            Self::Center => "center",
            Self::MiddleRight => "middle-right",
            Self::BottomLeft => "bottom-left",
            Self::BottomCenter => "bottom-center",
            Self::BottomRight => "bottom-right",
            Self::Custom => "custom",
        }
    }

    /// Dari ID; yang tidak dikenal menjadi bawaan (tengah bawah).
    #[must_use]
    pub fn from_id(id: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|a| a.id() == id)
            .unwrap_or_default()
    }

    /// Nama untuk pengguna.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::TopLeft => recco_i18n::t!("core.anchor.top_left"),
            Self::TopCenter => recco_i18n::t!("core.anchor.top_center"),
            Self::TopRight => recco_i18n::t!("core.anchor.top_right"),
            Self::MiddleLeft => recco_i18n::t!("core.anchor.middle_left"),
            Self::Center => recco_i18n::t!("core.anchor.center"),
            Self::MiddleRight => recco_i18n::t!("core.anchor.middle_right"),
            Self::BottomLeft => recco_i18n::t!("core.anchor.bottom_left"),
            Self::BottomCenter => recco_i18n::t!("core.anchor.bottom_center"),
            Self::BottomRight => recco_i18n::t!("core.anchor.bottom_right"),
            Self::Custom => recco_i18n::t!("core.anchor.custom"),
        }
    }

    /// (kolom, baris) 0..=2 pada kisi 3 × 3; `None` untuk [`Anchor::Custom`].
    #[must_use]
    pub fn cell(self) -> Option<(u8, u8)> {
        let i = Self::ALL.iter().position(|a| *a == self)?;
        (i < 9).then(|| {
            (
                u8::try_from(i % 3).unwrap_or(0),
                u8::try_from(i / 3).unwrap_or(0),
            )
        })
    }

    /// Jangkar pada sel kisi (kolom, baris).
    #[must_use]
    pub fn from_cell(col: u8, row: u8) -> Self {
        let i = usize::from(row.min(2)) * 3 + usize::from(col.min(2));
        Self::ALL.get(i).copied().unwrap_or_default()
    }
}

/// Rentang nilai pengaturan keystroke.
pub mod limits {
    use std::ops::RangeInclusive;
    /// Jarak dari tepi (px).
    pub const MARGIN: RangeInclusive<u32> = 0..=400;
    /// Jarak posisi khusus dari tepi kiri/atas (px).
    pub const OFFSET: RangeInclusive<u32> = 0..=8192;
    /// Ukuran (%).
    pub const SCALE: RangeInclusive<u32> = 50..=200;
    /// Opasitas latar (%).
    pub const OPACITY: RangeInclusive<u32> = 20..=100;
    /// Lama tampil (ms).
    pub const DURATION_MS: RangeInclusive<u32> = 500..=10_000;
    /// Jumlah riwayat.
    pub const MAX_ITEMS: RangeInclusive<u32> = 1..=6;
}

/// Tampilan overlay keystroke.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeystrokeStyle {
    /// Posisi.
    pub anchor: Anchor,
    /// Jarak dari tepi kiri dan atas area (px) untuk [`Anchor::Custom`].
    pub offset: (u32, u32),
    /// Jarak dari tepi area untuk jangkar (px).
    pub margin: u32,
    /// Ukuran relatif (100 = ukuran dasar pada video 1080p; mengecil mengikuti sisi terpendek area).
    pub scale_pct: u32,
    /// Opasitas latar (%).
    pub bg_opacity_pct: u32,
    /// Latar terang dengan teks gelap (bukan latar gelap dengan teks terang).
    pub light: bool,
    /// Lama tampil sebelum memudar (ms).
    pub duration_ms: u32,
    /// Jumlah tampilan yang bertumpuk.
    pub max_items: u32,
    /// Tampilkan klik dan gulir tetikus.
    pub mouse: bool,
}

impl Default for KeystrokeStyle {
    fn default() -> Self {
        Self {
            anchor: Anchor::BottomCenter,
            offset: (32, 32),
            margin: 32,
            scale_pct: 100,
            bg_opacity_pct: 80,
            light: false,
            duration_ms: 1_500,
            max_items: 3,
            mouse: false,
        }
    }
}

impl KeystrokeStyle {
    /// Semua nilai dijepit ke rentang yang sah ([`limits`]).
    #[must_use]
    pub fn clamped(self) -> Self {
        let c = |v: u32, r: std::ops::RangeInclusive<u32>| v.clamp(*r.start(), *r.end());
        Self {
            offset: (
                c(self.offset.0, limits::OFFSET),
                c(self.offset.1, limits::OFFSET),
            ),
            margin: c(self.margin, limits::MARGIN),
            scale_pct: c(self.scale_pct, limits::SCALE),
            bg_opacity_pct: c(self.bg_opacity_pct, limits::OPACITY),
            duration_ms: c(self.duration_ms, limits::DURATION_MS),
            max_items: c(self.max_items, limits::MAX_ITEMS),
            ..self
        }
    }
}

/// Faktor skala overlay untuk frame berukuran `frame`: sisi terpendek dibanding 1080, dikali ukuran pilihan. Area
/// 1280 × 720 memberi 0,67; area tegak 608 × 1080 memberi 0,56 (lebarnya yang terpendek).
#[must_use]
pub fn overlay_scale(frame: (u32, u32), scale_pct: u32) -> f64 {
    let short = f64::from(frame.0.min(frame.1).max(1));
    (short / 1080.0).max(0.25) * f64::from(scale_pct) / 100.0
}

/// Posisi kiri atas tiap baris riwayat (`sizes`, terlama dulu) di frame `frame`. Baris terbaru paling dekat ke tepi
/// jangkar (bawah untuk jangkar bawah dan tengah, atas untuk jangkar atas). Tidak pernah keluar dari frame.
#[must_use]
pub fn stack_positions(
    frame: (u32, u32),
    sizes: &[(u32, u32)],
    gap: u32,
    style: &KeystrokeStyle,
) -> Vec<(u32, u32)> {
    if sizes.is_empty() {
        return Vec::new();
    }
    let (fw, fh) = frame;
    let block_w = sizes.iter().map(|s| s.0).max().unwrap_or(0);
    let gaps = gap.saturating_mul(u32::try_from(sizes.len() - 1).unwrap_or(0));
    let block_h = sizes.iter().map(|s| s.1).sum::<u32>().saturating_add(gaps);
    let free_w = fw.saturating_sub(block_w);
    let free_h = fh.saturating_sub(block_h);
    let along = |cell: u8, free: u32| match cell {
        0 => style.margin.min(free),
        1 => free / 2,
        _ => free.saturating_sub(style.margin),
    };
    let (col, row, bx, by) = match style.anchor.cell() {
        Some((col, row)) => (col, row, along(col, free_w), along(row, free_h)),
        None => (0, 2, style.offset.0.min(free_w), style.offset.1.min(free_h)),
    };
    // Jangkar atas: terbaru di atas, jadi urutan ditumpuk terbalik.
    let newest_on_top = row == 0;
    let mut out = vec![(0, 0); sizes.len()];
    let mut y = by;
    let order: Vec<usize> = if newest_on_top {
        (0..sizes.len()).rev().collect()
    } else {
        (0..sizes.len()).collect()
    };
    for i in order {
        let (w, h) = sizes[i];
        let x = match col {
            0 => bx,
            1 => bx + (block_w - w) / 2,
            _ => bx + (block_w - w),
        };
        out[i] = (x.min(fw.saturating_sub(w)), y.min(fh.saturating_sub(h)));
        y = y.saturating_add(h).saturating_add(gap);
    }
    out
}

/// Satu tampilan di riwayat.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Item {
    keys: Vec<&'static str>,
    /// Ketikan yang terkumpul (bukan keycap); `keys` kosong.
    typed: Option<String>,
    count: u32,
    /// Masih ada tombol yang ditekan: tidak memudar.
    live: bool,
    /// Hanya pengubah (Ctrl, Shift, ...): berubah menjadi kombinasi saat tombol lain ditekan.
    mods_only: bool,
    /// Waktu terakhir berubah atau dilepas.
    since: u64,
}

/// Tampilan yang terlihat sekarang.
#[derive(Debug, Clone, PartialEq)]
pub struct Shown {
    /// Label keycap, mis. `["Ctrl", "Shift", "S"]`; kosong untuk ketikan.
    pub keys: Vec<&'static str>,
    /// Ketikan yang terkumpul, mis. `"Halo dunia"`, paling banyak [`TYPED_MAX_CHARS`] karakter terakhir.
    pub text: Option<String>,
    /// Ditekan berturut-turut (≥ 1).
    pub count: u32,
    /// 0..=1 (memudar di akhir).
    pub alpha: f32,
}

/// Penggabung tombol menjadi kombinasi dan riwayat pendek.
#[derive(Debug, Clone)]
pub struct Tracker {
    held: Vec<u16>,
    /// Waktu kejadian tombol terakhir (termasuk pengulangan otomatis).
    last_event: u64,
    items: VecDeque<Item>,
    max_items: usize,
    duration_ms: u64,
    mouse: bool,
}

impl Tracker {
    /// Penggabung dengan jumlah riwayat, lama tampil, dan klik tetikus dari `style`.
    #[must_use]
    pub fn new(style: &KeystrokeStyle) -> Self {
        let s = style.clamped();
        Self {
            held: Vec::new(),
            last_event: 0,
            items: VecDeque::new(),
            max_items: usize::try_from(s.max_items).unwrap_or(3),
            duration_ms: u64::from(s.duration_ms),
            mouse: s.mouse,
        }
    }

    /// Lupakan semua tombol dan riwayat.
    pub fn clear(&mut self) {
        self.held.clear();
        self.items.clear();
    }

    fn modifiers(&self) -> Vec<&'static str> {
        let mut m: Vec<Modifier> = self.held.iter().filter_map(|c| Modifier::of(*c)).collect();
        m.sort();
        m.dedup();
        m.into_iter().map(Modifier::label).collect()
    }

    fn push(&mut self, item: Item, now: u64) {
        for i in &mut self.items {
            if i.live {
                i.live = false;
                i.since = now;
            }
        }
        self.items.push_back(item);
        while self.items.len() > self.max_items {
            self.items.pop_front();
        }
    }

    fn visible(&self, item: &Item, now: u64) -> bool {
        item.live || now < item.since + self.duration_ms + FADE_MS
    }

    /// Kombinasi baru, atau tambah hitungan bila sama dengan yang terakhir dan masih terlihat.
    fn combo(&mut self, keys: Vec<&'static str>, live: bool, now: u64) {
        if let Some(last) = self.items.back()
            && (last.live && last.mods_only || last.keys == keys && self.visible(last, now))
            && let Some(last) = self.items.back_mut()
        {
            if last.mods_only {
                last.mods_only = false;
            } else {
                last.count += 1;
            }
            last.keys = keys;
            last.live = live;
            last.since = now;
            return;
        }
        self.push(
            Item {
                keys,
                typed: None,
                count: 1,
                live,
                mods_only: false,
                since: now,
            },
            now,
        );
    }

    /// Kejadian tombol keyboard atau tombol tetikus.
    pub fn key(&mut self, code: u16, state: KeyState, now: u64) {
        let mouse_button = matches!(code, BTN_LEFT | BTN_RIGHT | BTN_MIDDLE);
        if mouse_button && !self.mouse {
            return;
        }
        self.last_event = now;
        match state {
            KeyState::Repeated => return,
            KeyState::Released => {
                self.held.retain(|c| *c != code);
                if self.held.is_empty() {
                    for i in &mut self.items {
                        if i.live {
                            i.live = false;
                            i.since = now;
                        }
                    }
                }
                return;
            }
            KeyState::Pressed => {}
        }
        let Some(label) = key_label(code) else {
            return;
        };
        if !self.held.contains(&code) {
            self.held.push(code);
        }
        if self.type_key(code, now) {
            return;
        }
        let mods = self.modifiers();
        if Modifier::of(code).is_some() {
            // Shift di tengah ketikan hanya mengubah huruf berikutnya, bukan tampilan baru.
            if Modifier::of(code) == Some(Modifier::Shift) && mods == ["Shift"] && self.typing(now)
            {
                return;
            }
            match self.items.back_mut() {
                Some(last) if last.live && last.mods_only => {
                    last.keys = mods;
                    last.since = now;
                }
                _ => self.push(
                    Item {
                        keys: mods,
                        typed: None,
                        count: 1,
                        live: true,
                        mods_only: true,
                        since: now,
                    },
                    now,
                ),
            }
            return;
        }
        let mut keys = mods;
        keys.push(label);
        self.combo(keys, true, now);
    }

    /// Ketikan terakhir masih terlihat dan dapat disambung.
    fn typing(&self, now: u64) -> bool {
        self.items
            .back()
            .is_some_and(|i| i.typed.is_some() && self.visible(i, now))
    }

    /// Tombol karakter tanpa Ctrl, Alt, atau Super menyambung ketikan (huruf dan angka juga memulai ketikan baru;
    /// spasi dan Backspace hanya menyambung). Mengembalikan `true` bila tombol sudah ditangani sebagai ketikan.
    fn type_key(&mut self, code: u16, now: u64) -> bool {
        let held_mods: Vec<Modifier> = self.held.iter().filter_map(|c| Modifier::of(*c)).collect();
        if held_mods.iter().any(|m| *m != Modifier::Shift) {
            return false;
        }
        let shift = !held_mods.is_empty();
        if code == BACKSPACE {
            if !self.typing(now) {
                return false;
            }
            if let Some(last) = self.items.back_mut()
                && let Some(t) = last.typed.as_mut()
            {
                t.pop();
                last.since = now;
                if t.is_empty() {
                    self.items.pop_back();
                }
            }
            return true;
        }
        let Some((plain, shifted)) = typed_char(code) else {
            return false;
        };
        let c = if shift { shifted } else { plain };
        if self.typing(now) {
            if let Some(last) = self.items.back_mut()
                && let Some(t) = last.typed.as_mut()
            {
                t.push(c);
                last.since = now;
            }
            return true;
        }
        if c == ' ' {
            return false;
        }
        // Shift yang baru saja ditekan untuk huruf pertama: tampilan "Shift" diganti ketikan.
        if self
            .items
            .back()
            .is_some_and(|i| i.live && i.mods_only && i.keys == ["Shift"])
        {
            self.items.pop_back();
        }
        self.push(
            Item {
                keys: Vec::new(),
                typed: Some(c.to_string()),
                count: 1,
                live: false,
                mods_only: false,
                since: now,
            },
            now,
        );
        true
    }

    /// Gulir tetikus (`up` = menjauhi pengguna). Diabaikan bila klik tetikus tidak ditampilkan.
    pub fn wheel(&mut self, up: bool, now: u64) {
        if !self.mouse {
            return;
        }
        let mut keys = self.modifiers();
        keys.push(if up {
            t!("core.key.scroll_up")
        } else {
            t!("core.key.scroll_down")
        });
        self.combo(keys, false, now);
    }

    /// Tampilan yang terlihat pada `now`, terlama dulu; yang sudah habis dibuang.
    pub fn shown(&mut self, now: u64) -> Vec<Shown> {
        for i in &mut self.items {
            if i.live && now.saturating_sub(i.since) > LIVE_MAX_MS {
                i.live = false;
                i.since = now;
            }
        }
        // Pelepasan yang tidak terbaca: lupakan tombol yang ditahan setelah lama tanpa kejadian tombol. Ketikan tidak
        // pernah live, jadi syarat "tidak ada yang live" akan menghapus Shift yang masih ditahan di tengah ketikan.
        if now.saturating_sub(self.last_event) > LIVE_MAX_MS {
            self.held.clear();
        }
        let (duration, items) = (self.duration_ms, &mut self.items);
        items.retain(|i| i.live || now < i.since + duration + FADE_MS);
        items
            .iter()
            .map(|i| {
                let alpha = if i.live {
                    1.0
                } else {
                    let t = now.saturating_sub(i.since);
                    if t <= duration {
                        1.0
                    } else {
                        let f = (t - duration) as f32 / FADE_MS as f32;
                        (1.0 - f).clamp(0.0, 1.0)
                    }
                };
                Shown {
                    keys: i.keys.clone(),
                    text: i.typed.as_deref().map(tail),
                    count: i.count,
                    alpha,
                }
            })
            .collect()
    }
}

/// Bagian akhir ketikan yang muat ditampilkan.
fn tail(s: &str) -> String {
    let n = s.chars().count();
    if n <= TYPED_MAX_CHARS {
        return s.to_owned();
    }
    let rest: String = s.chars().skip(n - (TYPED_MAX_CHARS - 1)).collect();
    format!("…{rest}")
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;

    const CTRL: u16 = 29;
    const SHIFT: u16 = 42;
    const ALT: u16 = 56;
    const TAB: u16 = 15;
    const S: u16 = 31;
    const F5: u16 = 63;
    const SPACE: u16 = 57;
    const ENTER: u16 = 28;

    /// Ketik tombol-tombol `codes` (tekan lalu lepas) mulai `start`, 100 ms per tombol; kembalikan waktu sesudahnya.
    fn tap(t: &mut Tracker, codes: &[u16], start: u64) -> u64 {
        let mut now = start;
        for c in codes {
            t.key(*c, KeyState::Pressed, now);
            t.key(*c, KeyState::Released, now + 30);
            now += 100;
        }
        now
    }

    /// Kode tombol untuk huruf kecil, angka, dan spasi (tata letak US).
    fn codes(text: &str) -> Vec<u16> {
        text.chars()
            .map(|ch| {
                (0u16..128)
                    .find(|c| typed_char(*c).is_some_and(|(p, _)| p == ch))
                    .unwrap()
            })
            .collect()
    }

    #[test]
    fn typing_collects_words_into_one_item() {
        let mut t = tracker();
        let now = tap(&mut t, &codes("halo dunia"), 0);
        assert_eq!(keys(&mut t, now), ["«halo dunia»"]);
    }

    #[test]
    fn shift_makes_capitals_and_symbols_without_a_shift_item() {
        let mut t = tracker();
        t.key(SHIFT, KeyState::Pressed, 0);
        let now = tap(&mut t, &codes("h"), 10);
        t.key(SHIFT, KeyState::Released, now);
        let now = tap(&mut t, &codes("ai"), now + 10);
        t.key(SHIFT, KeyState::Pressed, now);
        let now = tap(&mut t, &codes("1"), now + 10);
        t.key(SHIFT, KeyState::Released, now);
        assert_eq!(keys(&mut t, now + 10), ["«Hai!»"]);
    }

    #[test]
    fn shift_held_across_frames_keeps_capitals() {
        let mut t = tracker();
        let now = tap(&mut t, &codes("a"), 0);
        t.key(SHIFT, KeyState::Pressed, now);
        t.shown(now + 5);
        let mut now = now + 10;
        for c in codes("bc") {
            t.key(c, KeyState::Pressed, now);
            t.shown(now + 5);
            t.key(c, KeyState::Released, now + 30);
            t.shown(now + 35);
            now += 100;
        }
        t.key(SHIFT, KeyState::Released, now);
        assert_eq!(keys(&mut t, now + 10), ["«aBC»"]);

        let mut t = tracker();
        t.key(SHIFT, KeyState::Pressed, 0);
        t.shown(5);
        let mut now = 10;
        for c in codes("hai") {
            t.key(c, KeyState::Pressed, now);
            t.shown(now + 5);
            t.key(c, KeyState::Released, now + 30);
            t.shown(now + 35);
            now += 100;
        }
        assert_eq!(keys(&mut t, now), ["«HAI»"]);
    }

    #[test]
    fn backspace_edits_and_combos_stay_keycaps() {
        let mut t = tracker();
        let now = tap(&mut t, &codes("abx"), 0);
        let now = tap(&mut t, &[14], now);
        let now = tap(&mut t, &codes("c"), now);
        assert_eq!(keys(&mut t, now), ["«abc»"]);
        // Ctrl + S tetap kombinasi; huruf sesudahnya memulai ketikan baru.
        t.key(CTRL, KeyState::Pressed, now);
        let now = tap(&mut t, &[S], now + 10);
        t.key(CTRL, KeyState::Released, now);
        let now = tap(&mut t, &[ENTER], now + 10);
        let now = tap(&mut t, &codes("ok"), now);
        assert_eq!(keys(&mut t, now), ["Ctrl + S", "Enter", "«ok»"]);
    }

    #[test]
    fn lone_space_is_a_keycap_and_long_text_keeps_the_end() {
        let mut t = tracker();
        let now = tap(&mut t, &[SPACE], 0);
        assert_eq!(keys(&mut t, now), ["Space"]);
        let mut t = tracker();
        let text = "abcdefghij".repeat(4);
        let now = tap(&mut t, &codes(&text), 0);
        let shown = t.shown(now);
        let s = shown[0].text.as_deref().unwrap();
        assert_eq!(s.chars().count(), TYPED_MAX_CHARS);
        assert!(s.starts_with('…') && s.ends_with("ghij"), "{s}");
    }

    #[test]
    fn typing_pause_starts_a_new_item_after_it_fades() {
        let mut t = tracker();
        let now = tap(&mut t, &codes("satu"), 0);
        let now = tap(&mut t, &codes("dua"), now + 1_500 + FADE_MS + 10);
        assert_eq!(keys(&mut t, now), ["«dua»"]);
    }

    fn tracker() -> Tracker {
        Tracker::new(&KeystrokeStyle::default())
    }

    fn keys(t: &mut Tracker, now: u64) -> Vec<String> {
        t.shown(now)
            .into_iter()
            .map(|s| {
                if let Some(text) = s.text {
                    return format!("«{text}»");
                }
                let k = s.keys.join(" + ");
                if s.count > 1 {
                    format!("{k} ×{}", s.count)
                } else {
                    k
                }
            })
            .collect()
    }

    #[test]
    fn labels_cover_modifiers_function_keys_and_arrows() {
        assert_eq!(key_label(97), Some("Ctrl"));
        assert_eq!(key_label(125), Some("Super"));
        assert_eq!(key_label(59), Some("F1"));
        assert_eq!(key_label(68), Some("F10"));
        assert_eq!(key_label(88), Some("F12"));
        assert_eq!(key_label(2), Some("1"));
        assert_eq!(key_label(11), Some("0"));
        assert_eq!(key_label(103), Some("↑"));
        assert_eq!(key_label(28), Some("Enter"));
        assert_eq!(key_label(1), Some("Esc"));
        assert_eq!(key_label(57), Some("Space"));
        assert_eq!(key_label(S), Some("S"));
        assert_eq!(key_label(0), None);
        assert_eq!(key_label(240), None);
    }

    #[test]
    fn combination_is_one_item_with_modifiers_in_fixed_order() {
        let mut t = tracker();
        t.key(SHIFT, KeyState::Pressed, 0);
        t.key(CTRL, KeyState::Pressed, 10);
        assert_eq!(
            keys(&mut t, 20),
            ["Ctrl + Shift"],
            "pengubah saja tampil saat ditahan"
        );
        t.key(S, KeyState::Pressed, 30);
        assert_eq!(
            keys(&mut t, 40),
            ["Ctrl + Shift + S"],
            "satu tampilan, bukan per huruf"
        );
        t.key(S, KeyState::Repeated, 50);
        t.key(S, KeyState::Released, 60);
        t.key(CTRL, KeyState::Released, 70);
        t.key(SHIFT, KeyState::Released, 80);
        assert_eq!(keys(&mut t, 90), ["Ctrl + Shift + S"]);
    }

    #[test]
    fn held_modifier_keeps_item_until_released_then_fades() {
        let mut t = tracker();
        t.key(ALT, KeyState::Pressed, 0);
        t.key(TAB, KeyState::Pressed, 10);
        t.key(TAB, KeyState::Released, 20);
        // Alt masih ditahan jauh melewati lama tampil: tetap terlihat penuh.
        let s = t.shown(3_000);
        assert_eq!(s.len(), 1);
        assert_eq!(s[0].keys, ["Alt", "Tab"]);
        assert_eq!(s[0].alpha, 1.0);
        t.key(ALT, KeyState::Released, 3_000);
        assert_eq!(
            t.shown(4_400)[0].alpha,
            1.0,
            "lama tampil 1,5 dtk setelah dilepas"
        );
        let fading = t.shown(4_650)[0].alpha;
        assert!(fading > 0.0 && fading < 1.0, "{fading}");
        assert!(t.shown(4_801).is_empty(), "hilang setelah memudar");
    }

    #[test]
    fn history_is_capped_and_newest_last() {
        let mut t = tracker();
        // F1..F4: tombol keycap, bukan karakter (huruf akan terkumpul menjadi ketikan).
        for (i, code) in [59u16, 60, 61, 62].into_iter().enumerate() {
            let now = i as u64 * 100;
            t.key(code, KeyState::Pressed, now);
            t.key(code, KeyState::Released, now + 10);
        }
        assert_eq!(
            keys(&mut t, 400),
            ["F2", "F3", "F4"],
            "maks. 3, terlama dibuang"
        );
    }

    #[test]
    fn same_key_again_counts_instead_of_stacking() {
        let mut t = tracker();
        for i in 0..3u64 {
            t.key(F5, KeyState::Pressed, i * 200);
            t.key(F5, KeyState::Released, i * 200 + 50);
        }
        assert_eq!(keys(&mut t, 700), ["F5 ×3"]);
        // Setelah hilang, mulai dari satu lagi.
        t.key(F5, KeyState::Pressed, 5_000);
        assert_eq!(keys(&mut t, 5_010), ["F5"]);
    }

    #[test]
    fn mouse_is_ignored_unless_enabled() {
        let mut t = tracker();
        t.key(BTN_LEFT, KeyState::Pressed, 0);
        t.wheel(true, 0);
        assert!(t.shown(10).is_empty());

        let mut t = Tracker::new(&KeystrokeStyle {
            mouse: true,
            ..KeystrokeStyle::default()
        });
        t.key(CTRL, KeyState::Pressed, 0);
        t.key(BTN_LEFT, KeyState::Pressed, 10);
        t.key(BTN_LEFT, KeyState::Released, 20);
        t.key(CTRL, KeyState::Released, 30);
        t.wheel(false, 40);
        t.wheel(false, 50);
        assert_eq!(keys(&mut t, 60), ["Ctrl + Klik kiri", "Gulir ↓ ×2"]);
    }

    #[test]
    fn stuck_key_stops_being_live() {
        let mut t = tracker();
        t.key(CTRL, KeyState::Pressed, 0);
        assert_eq!(t.shown(4_000).len(), 1);
        let s = t.shown(5_001);
        assert_eq!(s[0].alpha, 1.0);
        assert!(t.shown(5_001 + 1_500 + FADE_MS).is_empty());
    }

    #[test]
    fn anchors_roundtrip_and_cells() {
        for a in Anchor::ALL {
            assert_eq!(Anchor::from_id(a.id()), a);
            if let Some((c, r)) = a.cell() {
                assert_eq!(Anchor::from_cell(c, r), a);
            }
        }
        assert_eq!(Anchor::from_id("x"), Anchor::BottomCenter);
        assert_eq!(Anchor::Custom.cell(), None);
    }

    fn style(anchor: Anchor) -> KeystrokeStyle {
        KeystrokeStyle {
            anchor,
            margin: 20,
            ..KeystrokeStyle::default()
        }
    }

    #[test]
    fn overlay_scales_with_the_short_side_of_the_area() {
        assert!((overlay_scale((1920, 1080), 100) - 1.0).abs() < 1e-9);
        assert!((overlay_scale((1280, 720), 100) - 0.6667).abs() < 1e-3);
        assert!((overlay_scale((608, 1080), 100) - 0.5630).abs() < 1e-3);
        assert!((overlay_scale((1280, 720), 150) - 1.0).abs() < 1e-9);
        assert!(overlay_scale((64, 64), 100) >= 0.25);
    }

    #[test]
    fn positions_follow_anchor_and_stay_inside_608x1080_and_1280x720() {
        for frame in [(608u32, 1080u32), (1280, 720)] {
            let sizes = [(200, 50), (300, 50), (150, 50)];
            let (fw, fh) = frame;
            let bottom = stack_positions(frame, &sizes, 10, &style(Anchor::BottomCenter));
            // Terbaru (terakhir) paling bawah, tengah horizontal, 20 px dari tepi bawah.
            assert_eq!(bottom[2], ((fw - 150) / 2, fh - 20 - 50));
            assert_eq!(bottom[0].1 + 50 + 10, bottom[1].1);
            let top = stack_positions(frame, &sizes, 10, &style(Anchor::TopLeft));
            assert_eq!(top[2], (20, 20), "jangkar atas: terbaru paling atas");
            let right = stack_positions(frame, &sizes, 10, &style(Anchor::MiddleRight));
            assert_eq!(right[1].0 + 300, fw - 20);
            for a in Anchor::ALL {
                for ((x, y), (w, h)) in stack_positions(frame, &sizes, 10, &style(a))
                    .iter()
                    .zip(sizes)
                {
                    assert!(x + w <= fw && y + h <= fh, "{a:?} {frame:?}");
                }
            }
        }
    }

    #[test]
    fn custom_offset_is_clamped_inside_the_area() {
        let s = KeystrokeStyle {
            anchor: Anchor::Custom,
            offset: (5000, 40),
            ..KeystrokeStyle::default()
        };
        let p = stack_positions((608, 1080), &[(200, 50)], 10, &s);
        assert_eq!(p[0], (408, 40));
        // Lebih lebar dari frame: menempel di kiri, tidak negatif.
        let p = stack_positions((100, 100), &[(300, 50)], 10, &s);
        assert_eq!(p[0], (0, 40));
    }

    #[test]
    fn style_values_are_clamped() {
        let s = KeystrokeStyle {
            margin: 9999,
            scale_pct: 1,
            bg_opacity_pct: 0,
            duration_ms: 1,
            max_items: 99,
            ..KeystrokeStyle::default()
        }
        .clamped();
        assert_eq!(
            (
                s.margin,
                s.scale_pct,
                s.bg_opacity_pct,
                s.duration_ms,
                s.max_items
            ),
            (400, 50, 20, 500, 6)
        );
    }
}
