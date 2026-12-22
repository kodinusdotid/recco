//! Overlay merek yang digambar ke dalam video: logo pengguna, watermark bar, dan penghitung FPS.
//! Hanya pengaturan dan hitungan tata letak; penggambarannya ada di `recco-gst`.

/// Tinggi watermark bar sebagai persen tinggi video. Isi video diperkecil ke sisa tingginya; teks dan logo di dalam
/// bar mengikuti nilai ini.
pub const BAR_HEIGHT_PCT: f64 = 10.0;
/// Jarak logo dan FPS dari tepi, persen sisi pendek video (berlaku sama untuk landscape dan portrait).
pub const MARGIN_PCT: f64 = 2.0;
/// Batas lebar logo di pojok, persen lebar video, agar logo yang sangat lebar tidak menutupi video portrait.
pub const LOGO_MAX_WIDTH_PCT: f64 = 40.0;
/// Tinggi logo yang sah, persen tinggi video.
pub const LOGO_HEIGHT_RANGE: std::ops::RangeInclusive<u32> = 2..=30;

/// Pojok video.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Corner {
    /// Kiri atas.
    TopLeft,
    /// Kanan atas.
    #[default]
    TopRight,
    /// Kiri bawah.
    BottomLeft,
    /// Kanan bawah.
    BottomRight,
}

impl Corner {
    /// Semua pojok, urutan baca.
    pub const ALL: [Self; 4] = [
        Self::TopLeft,
        Self::TopRight,
        Self::BottomLeft,
        Self::BottomRight,
    ];

    /// ID di `config.toml`.
    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Self::TopLeft => "top-left",
            Self::TopRight => "top-right",
            Self::BottomLeft => "bottom-left",
            Self::BottomRight => "bottom-right",
        }
    }

    /// Pojok dari ID; `None` bila tidak dikenal.
    #[must_use]
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.id() == id)
    }

    fn is_left(self) -> bool {
        matches!(self, Self::TopLeft | Self::BottomLeft)
    }

    fn is_bottom(self) -> bool {
        matches!(self, Self::BottomLeft | Self::BottomRight)
    }
}

/// Pengaturan overlay merek untuk satu rekaman.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Branding {
    /// Tampilkan logo di pojok.
    pub logo_enabled: bool,
    /// Berkas logo pengguna; kosong = belum dipilih.
    pub logo_path: String,
    /// Pojok logo.
    pub logo_corner: Corner,
    /// Tinggi logo, persen tinggi video.
    pub logo_height_pct: u32,
    /// Tampilkan watermark bar.
    pub bar_enabled: bool,
    /// Warna bar `0xRRGGBB`.
    pub bar_color: u32,
    /// Tampilkan penghitung FPS.
    pub fps_enabled: bool,
    /// Pojok penghitung FPS.
    pub fps_corner: Corner,
}

impl Default for Branding {
    fn default() -> Self {
        Self {
            logo_enabled: false,
            logo_path: String::new(),
            logo_corner: Corner::TopRight,
            logo_height_pct: 8,
            bar_enabled: false,
            bar_color: 0x00_0000,
            fps_enabled: false,
            fps_corner: Corner::TopLeft,
        }
    }
}

impl Branding {
    /// Ada yang harus digambar.
    #[must_use]
    pub fn any(&self) -> bool {
        self.logo_enabled && !self.logo_path.is_empty() || self.bar_enabled || self.fps_enabled
    }

    /// Logo yang tampil di mana; watermark bar meniadakan logo pojok. `has_logo` = berkas logo pengguna berhasil dibaca.
    #[must_use]
    pub fn logo_slots(&self, has_logo: bool) -> LogoSlots {
        LogoSlots {
            corner: has_logo && self.logo_enabled && !self.bar_enabled,
            bar_user_logo: has_logo && self.bar_enabled,
        }
    }
}

/// Penempatan logo setelah aturan override diterapkan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LogoSlots {
    /// Logo pengguna digambar di pojok.
    pub corner: bool,
    /// Bar memakai logo pengguna; bila tidak, logo Recco.
    pub bar_user_logo: bool,
}

/// Persegi panjang dalam piksel video.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    /// Kiri.
    pub x: u32,
    /// Atas.
    pub y: u32,
    /// Lebar.
    pub w: u32,
    /// Tinggi.
    pub h: u32,
}

fn pct(of: u32, pct: f64) -> u32 {
    (f64::from(of) * pct / 100.0).round() as u32
}

/// Tinggi watermark bar untuk video setinggi `frame_h`; genap, sesuai syarat subsampling 4:2:0.
#[must_use]
pub fn bar_height(frame_h: u32) -> u32 {
    (pct(frame_h, BAR_HEIGHT_PCT) & !1).max(2)
}

/// Tempat isi video di atas bar: rasio tetap, di tengah, lebar dan offset genap.
#[must_use]
pub fn content_rect(frame: (u32, u32)) -> Rect {
    let h = frame.1.saturating_sub(bar_height(frame.1)).max(2);
    let w = u64::from(frame.0) * u64::from(h) / u64::from(frame.1.max(1));
    let side = (frame.0.saturating_sub(u32::try_from(w).unwrap_or(frame.0)) / 2) & !1;
    Rect {
        x: side,
        y: 0,
        w: frame.0.saturating_sub(2 * side),
        h,
    }
}

/// Jarak pojok untuk video `frame`.
#[must_use]
pub fn margin(frame: (u32, u32)) -> u32 {
    pct(frame.0.min(frame.1), MARGIN_PCT)
}

/// Lebar yang mempertahankan rasio gambar `src` pada tinggi `h`.
#[must_use]
pub fn width_for(src: (u32, u32), h: u32) -> u32 {
    let w = u64::from(h) * u64::from(src.0) + u64::from(src.1) / 2;
    u32::try_from(w / u64::from(src.1.max(1)))
        .unwrap_or(u32::MAX)
        .max(1)
}

/// Ukuran logo pojok untuk gambar berukuran `src` di video `frame`.
#[must_use]
pub fn logo_size(frame: (u32, u32), src: (u32, u32), height_pct: u32) -> (u32, u32) {
    let height_pct = height_pct.clamp(*LOGO_HEIGHT_RANGE.start(), *LOGO_HEIGHT_RANGE.end());
    let h = pct(frame.1, f64::from(height_pct)).max(1);
    let w = width_for(src, h);
    let max_w = pct(frame.0, LOGO_MAX_WIDTH_PCT).max(1);
    if w <= max_w {
        (w, h)
    } else {
        (max_w, width_for((src.1, src.0), max_w))
    }
}

/// Letak logo dan FPS di dalam `area` isi video. Bila keduanya di pojok yang sama, logo menempel di pojok dan FPS
/// ditumpuk ke arah tengah video.
#[must_use]
pub fn place_corners(
    frame: (u32, u32),
    area: Rect,
    logo: Option<((u32, u32), Corner)>,
    fps: Option<((u32, u32), Corner)>,
) -> (Option<Rect>, Option<Rect>) {
    let m = margin(frame);
    let place = |(w, h): (u32, u32), corner: Corner, stacked: u32| {
        let x = if corner.is_left() {
            area.x.saturating_add(m)
        } else {
            (area.x + area.w).saturating_sub(w.saturating_add(m))
        };
        let y = if corner.is_bottom() {
            (area.y + area.h).saturating_sub(m.saturating_add(stacked).saturating_add(h))
        } else {
            area.y.saturating_add(m).saturating_add(stacked)
        };
        Rect {
            x: x.min(frame.0.saturating_sub(w)),
            y: y.min(frame.1.saturating_sub(h)),
            w,
            h,
        }
    };
    let logo_rect = logo.map(|(size, c)| place(size, c, 0));
    let fps_rect = fps.map(|(size, c)| {
        let stacked = match logo {
            Some(((_, lh), lc)) if lc == c => lh.saturating_add((m / 2).max(2)),
            _ => 0,
        };
        place(size, c, stacked)
    });
    (logo_rect, fps_rect)
}

/// Lebar jendela ukur dan selang pembaruan FPS (ns).
pub const FPS_WINDOW_NS: u64 = 1_000_000_000;
/// Angka FPS diganti dua kali per detik.
pub const FPS_UPDATE_NS: u64 = 500_000_000;

/// FPS frame sumber pada waktu video `t`, dari waktu tiba `arrivals` (urut naik). Nilai hanya berubah pada
/// kelipatan [`FPS_UPDATE_NS`]; tidak melebihi `target` karena kelebihan frame sumber tidak masuk video.
/// `None` = belum cukup data (setengah detik pertama).
#[must_use]
pub fn fps_at(arrivals: impl Iterator<Item = u64>, t: u64, start: u64, target: u32) -> Option<u32> {
    let end = start + (t.saturating_sub(start) / FPS_UPDATE_NS) * FPS_UPDATE_NS;
    let span = (end - start).min(FPS_WINDOW_NS);
    if span == 0 {
        return None;
    }
    let from = end - span;
    let n = arrivals.filter(|&a| a >= from && a < end).count() as u64;
    let fps = (n * 1_000_000_000 + span / 2) / span;
    Some(u32::try_from(fps).unwrap_or(u32::MAX).min(target))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    const SIZES: [(u32, u32); 3] = [(1280, 720), (1920, 1080), (1080, 1920)];

    fn inside(frame: (u32, u32), r: Rect) -> bool {
        r.x + r.w <= frame.0 && r.y + r.h <= frame.1
    }

    fn overlap(a: Rect, b: Rect) -> bool {
        a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h
    }

    #[test]
    fn bar_and_logo_follow_the_video_size() {
        assert_eq!(SIZES.map(|s| bar_height(s.1)), [72, 108, 192]);
        assert_eq!(
            SIZES.map(content_rect).map(|r| (r.x, r.w, r.h)),
            [(64, 1152, 648), (96, 1728, 972), (54, 972, 1728)]
        );
        assert_eq!(logo_size((1920, 1080), (200, 100), 8), (172, 86));
        assert_eq!(logo_size((1280, 720), (200, 100), 8), (116, 58));
        // Logo sangat lebar di portrait: dibatasi lebar, rasio tetap.
        assert_eq!(logo_size((1080, 1920), (1000, 100), 8), (432, 43));
    }

    #[test]
    fn every_corner_pair_stays_inside_above_the_bar_without_overlap() {
        for frame in SIZES {
            let full = Rect {
                x: 0,
                y: 0,
                w: frame.0,
                h: frame.1,
            };
            for area in [full, content_rect(frame)] {
                for lc in Corner::ALL {
                    for fc in Corner::ALL {
                        let logo = logo_size(frame, (300, 100), 8);
                        let (l, f) =
                            place_corners(frame, area, Some((logo, lc)), Some(((90, 30), fc)));
                        let (l, f) = (l.unwrap(), f.unwrap());
                        assert!(inside(frame, l) && inside(frame, f));
                        assert!(l.y + l.h <= area.h && l.x >= area.x, "{frame:?} {lc:?}");
                        assert!(f.y + f.h <= area.h && f.x >= area.x, "{frame:?} {fc:?}");
                        assert!(!overlap(l, f), "{frame:?} {lc:?} {fc:?} {l:?} {f:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn watermark_bar_replaces_the_corner_logo() {
        let mut b = Branding {
            logo_enabled: true,
            ..Branding::default()
        };
        let slots = |corner, bar_user_logo| LogoSlots {
            corner,
            bar_user_logo,
        };
        assert_eq!(b.logo_slots(true), slots(true, false));
        assert_eq!(b.logo_slots(false), slots(false, false));
        b.bar_enabled = true;
        assert_eq!(b.logo_slots(true), slots(false, true));
        assert_eq!(b.logo_slots(false), slots(false, false));
    }

    #[test]
    fn fps_counts_source_frames_and_changes_twice_a_second() {
        let ms = 1_000_000;
        // 10 frame per detik selama 2 detik.
        let a: Vec<u64> = (0..20).map(|i| i * 100 * ms).collect();
        let at = |t: u64| fps_at(a.iter().copied(), t * ms, 0, 30);
        assert_eq!(at(499), None);
        assert_eq!(at(500), Some(10));
        assert_eq!(at(1000), at(1499));
        assert_eq!(at(1500), Some(10));
        // Sumber berhenti mengirim: turun ke nol.
        assert_eq!(at(3500), Some(0));
        // Sumber lebih cepat dari target: dibatasi target.
        let fast = (0..120u64).map(|i| i * 1000 * ms / 60);
        assert_eq!(fps_at(fast, 1500 * ms, 0, 30), Some(30));
    }

    #[test]
    fn corner_ids_round_trip() {
        for c in Corner::ALL {
            assert_eq!(Corner::from_id(c.id()), Some(c));
        }
        assert_eq!(Corner::from_id("tengah"), None);
    }
}
