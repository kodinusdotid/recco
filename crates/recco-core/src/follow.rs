//! Geometri mode "Ikuti Mouse": ukuran area rekaman dan posisi area yang mengikuti kursor.
//!
//! Fungsi murni, tanpa sumber posisi kursor. Koordinat dalam piksel frame stream (sama dengan koordinat
//! `videocrop`), bukan koordinat GTK atau desktop global. Lihat `docs/adr/ADR-0003-around-mouse-cursor-source.md` untuk sumber posisi
//! kursor dan batasannya.

/// Ukuran area rekaman yang ditawarkan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FollowSize {
    /// Ukuran tetap (lebar, tinggi) dari daftar preset atau masukan pengguna.
    Fixed(u32, u32),
    /// Seluruh monitor: area tidak bergerak.
    Fullscreen,
}

/// Preset (label, lebar, tinggi). Semua 16:9 dengan sisi genap. `854x480` dari versi lama tetap dibaca dari
/// konfigurasi sebagai ukuran `LxT` biasa, hanya tidak lagi ditawarkan.
pub const PRESETS: &[(&str, u32, u32)] = &[
    ("360p", 640, 360),
    ("450p", 800, 450),
    ("HD 720p", 1280, 720),
    ("Full HD 1080p", 1920, 1080),
];

/// Preset bawaan: HD cukup tajam untuk tutorial dan muat di monitor 1080p dengan ruang untuk bergerak.
pub const DEFAULT_SIZE: FollowSize = FollowSize::Fixed(1280, 720);

/// Sisi terkecil yang diterima untuk ukuran kustom.
pub const MIN_SIDE: u32 = 64;
/// Sisi terbesar yang diterima untuk ukuran kustom bila ukuran layar belum diketahui: lebar frame maksimum H.264
/// level 6.2 (8192 × 4320). Bila ukuran layar diketahui, layar itulah batasnya (lihat [`fit_within`]).
pub const MAX_SIDE: u32 = 8192;

/// Alasan ukuran kustom ditolak.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SizeError {
    /// Lebih kecil dari [`MIN_SIDE`].
    TooSmall,
    /// Lebih besar dari [`MAX_SIDE`].
    TooLarge,
}

/// Validasi ukuran kustom lalu bulatkan ke bawah menjadi genap (syarat encoder 4:2:0 seperti x264).
pub fn normalize_custom(w: u32, h: u32) -> Result<(u32, u32), SizeError> {
    if w < MIN_SIDE || h < MIN_SIDE {
        return Err(SizeError::TooSmall);
    }
    if w > MAX_SIDE || h > MAX_SIDE {
        return Err(SizeError::TooLarge);
    }
    Ok((w & !1, h & !1))
}

/// Perkecil `size` dengan rasio tetap sampai muat di `display`, lalu bulatkan ke bawah menjadi genap. Ukuran yang sudah
/// muat hanya dibulatkan. Dipakai agar area Sekitar Tetikus tidak pernah lebih besar dari layar: area itu sendiri yang
/// diperkecil, bukan diisi pinggiran hitam.
#[must_use]
pub fn fit_within(size: (u32, u32), display: (u32, u32)) -> (u32, u32) {
    let even = |v: u64| u32::try_from(v.max(2) & !1).unwrap_or(u32::MAX - 1);
    let (w, h) = (u64::from(size.0.max(2)), u64::from(size.1.max(2)));
    let (dw, dh) = (u64::from(display.0.max(2)), u64::from(display.1.max(2)));
    if w <= dw && h <= dh {
        return (even(w), even(h));
    }
    // Faktor terkecil dari kedua sumbu; dihitung dengan perkalian silang agar tidak ada pembulatan ke atas.
    if w * dh >= h * dw {
        (even(dw), even(h * dw / w))
    } else {
        (even(w * dh / h), even(dh))
    }
}

/// Sisi lain untuk sisi `side` yang diubah dengan rasio `ratio` (`(sisi yang diubah, sisi lain)`) terkunci, dibulatkan
/// ke bilangan terdekat.
#[must_use]
pub fn keep_ratio(side: u32, ratio: (u32, u32)) -> u32 {
    let (a, b) = (u64::from(ratio.0.max(1)), u64::from(ratio.1));
    u32::try_from((u64::from(side) * b + a / 2) / a).unwrap_or(u32::MAX)
}

/// Persegi panjang dalam piksel frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CropRect {
    /// Kiri.
    pub x: u32,
    /// Atas.
    pub y: u32,
    /// Lebar.
    pub w: u32,
    /// Tinggi.
    pub h: u32,
}

/// Ukuran crop untuk monitor `frame`: ukuran pilihan, dipotong ke ukuran monitor bila lebih besar, genap.
/// Ukuran keluaran tetap ukuran pilihan; sisa yang tidak ada di monitor diisi pita hitam oleh `videoscale
/// add-borders`, jadi tidak ada piksel dari luar monitor.
pub fn crop_size(size: FollowSize, frame: (u32, u32)) -> (u32, u32) {
    let (fw, fh) = (frame.0 & !1, frame.1 & !1);
    match size {
        FollowSize::Fullscreen => (fw, fh),
        FollowSize::Fixed(w, h) => (w.min(fw) & !1, h.min(fh) & !1),
    }
}

/// Posisi `(dx, dy)` area crop di dalam bingkai keluaran `out`. Biasanya (0, 0); bila monitor lebih kecil dari ukuran
/// pilihan, crop dipotong ke monitor (`crop_size`) dan diletakkan di tengah keluaran, sisanya hitam. Ukuran keluaran
/// tetap ukuran pilihan selama rekaman dan tidak ada piksel dari luar monitor.
#[must_use]
pub fn place_in_output(crop: (u32, u32), out: (u32, u32)) -> (u32, u32) {
    (
        (out.0.saturating_sub(crop.0) / 2) & !1,
        (out.1.saturating_sub(crop.1) / 2) & !1,
    )
}

/// Posisi kursor dari GNOME dipetakan ke piksel frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CursorPos {
    /// Kursor di atas monitor yang direkam.
    Inside(f64, f64),
    /// Kursor di monitor lain atau di luar area: area rekaman tetap di tepi terdekat (Follower menjepitnya).
    Outside(f64, f64),
}

/// Petakan posisi kursor dari meta `SPA_META_Cursor` ke piksel frame.
///
/// GNOME (mutter) mengirim posisi relatif terhadap monitor yang dibagikan, dalam piksel stream: skala tampilan
/// (100 %, 125 %, 200 %) dan posisi monitor di tata letak desktop (termasuk koordinat negatif monitor di kiri/atas)
/// sudah diterapkan oleh mutter, dan rotasi tercermin di ukuran stream. Yang tersisa hanya perbedaan ukuran stream
/// yang diumumkan portal (`stream`) dengan ukuran frame yang benar-benar disepakati (`frame`); tanpa ukuran portal,
/// posisi dipakai apa adanya. Kursor di monitor lain menghasilkan posisi di luar frame.
#[must_use]
pub fn cursor_in_frame(
    pos: (i32, i32),
    stream: Option<(u32, u32)>,
    frame: (u32, u32),
) -> CursorPos {
    let (sx, sy) = match stream {
        Some((w, h)) if w > 0 && h > 0 => (
            f64::from(frame.0) / f64::from(w),
            f64::from(frame.1) / f64::from(h),
        ),
        _ => (1.0, 1.0),
    };
    let (x, y) = (f64::from(pos.0) * sx, f64::from(pos.1) * sy);
    if x >= 0.0 && y >= 0.0 && x < f64::from(frame.0) && y < f64::from(frame.1) {
        CursorPos::Inside(x, y)
    } else {
        CursorPos::Outside(x, y)
    }
}

/// Pengikut kursor dengan zona mati dan pelunakan eksponensial.
///
/// Area baru bergerak bila kursor keluar dari zona tengah (`DEAD_ZONE` dari setengah ukuran area), lalu pusat area
/// mendekati titik yang menjaga kursor di tepi zona itu dengan konstanta waktu `TIME_CONSTANT`. Lompatan kursor
/// jauh (mis. pindah ujung layar) tidak membuat area meloncat: kecepatan dibatasi `MAX_SPEED` lebar area per
/// detik. Hasil selalu di dalam frame.
#[derive(Debug, Clone)]
pub struct Follower {
    frame: (u32, u32),
    size: (u32, u32),
    center: (f64, f64),
}

/// Bagian dari setengah lebar/tinggi area tempat kursor boleh bergerak tanpa menggeser area.
pub const DEAD_ZONE: f64 = 0.35;
/// Konstanta waktu pelunakan (detik).
pub const TIME_CONSTANT: f64 = 0.15;
/// Kecepatan maksimum area, dalam kelipatan ukuran area per detik.
pub const MAX_SPEED: f64 = 3.0;

impl Follower {
    /// Mulai dengan area berpusat di `cursor` (dipotong ke dalam frame).
    pub fn new(size: FollowSize, frame: (u32, u32), cursor: (f64, f64)) -> Self {
        let size = crop_size(size, frame);
        let mut f = Self {
            frame,
            size,
            center: cursor,
        };
        f.center = f.clamp_center(cursor);
        f
    }

    /// Ukuran crop (tetap selama rekaman).
    pub fn size(&self) -> (u32, u32) {
        self.size
    }

    /// Majukan `dt` detik menuju posisi kursor `cursor`, lalu kembalikan area crop.
    pub fn update(&mut self, cursor: (f64, f64), dt: f64) -> CropRect {
        let dt = dt.clamp(0.0, 0.5);
        let target = (
            axis_target(self.center.0, cursor.0, f64::from(self.size.0)),
            axis_target(self.center.1, cursor.1, f64::from(self.size.1)),
        );
        let target = self.clamp_center(target);
        let k = 1.0 - (-dt / TIME_CONSTANT).exp();
        let step = |c: f64, t: f64, side: u32| {
            let max = MAX_SPEED * f64::from(side) * dt;
            c + ((t - c) * k).clamp(-max, max)
        };
        self.center = self.clamp_center((
            step(self.center.0, target.0, self.size.0),
            step(self.center.1, target.1, self.size.1),
        ));
        self.rect()
    }

    /// Area crop untuk pusat saat ini.
    pub fn rect(&self) -> CropRect {
        let (w, h) = self.size;
        let left = |c: f64, side: u32, max: u32| -> u32 {
            let v = (c - f64::from(side) / 2.0).round();
            let hi = f64::from(max.saturating_sub(side));
            // Batas sudah dijaga clamp_center; clamp di sini menjamin nilai tak pernah keluar frame.
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let px = v.clamp(0.0, hi) as u32;
            px
        };
        CropRect {
            x: left(self.center.0, w, self.frame.0),
            y: left(self.center.1, h, self.frame.1),
            w,
            h,
        }
    }

    fn clamp_center(&self, c: (f64, f64)) -> (f64, f64) {
        let axis = |v: f64, side: u32, max: u32| {
            let half = f64::from(side) / 2.0;
            let hi = f64::from(max) - half;
            if hi <= half {
                f64::from(max) / 2.0
            } else if v.is_finite() {
                v.clamp(half, hi)
            } else {
                half
            }
        };
        (
            axis(c.0, self.size.0, self.frame.0),
            axis(c.1, self.size.1, self.frame.1),
        )
    }
}

/// Pusat yang dituju pada satu sumbu: tetap bila kursor di dalam zona mati, selain itu cukup bergeser agar kursor
/// berada tepat di tepi zona.
fn axis_target(center: f64, cursor: f64, side: f64) -> f64 {
    let zone = side / 2.0 * DEAD_ZONE;
    let d = cursor - center;
    if d > zone {
        cursor - zone
    } else if d < -zone {
        cursor + zone
    } else {
        center
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: (u32, u32) = (1920, 1080);

    fn inside(r: CropRect, frame: (u32, u32)) -> bool {
        r.x + r.w <= frame.0 && r.y + r.h <= frame.1
    }

    #[test]
    fn presets_are_even_and_default_is_listed() {
        for (_, w, h) in PRESETS {
            assert_eq!((w % 2, h % 2), (0, 0));
        }
        assert!(
            PRESETS
                .iter()
                .any(|p| FollowSize::Fixed(p.1, p.2) == DEFAULT_SIZE)
        );
    }

    #[test]
    fn brief_presets_are_offered() {
        let sizes: Vec<_> = PRESETS.iter().map(|p| (p.1, p.2)).collect();
        assert_eq!(sizes, [(640, 360), (800, 450), (1280, 720), (1920, 1080)]);
    }

    #[test]
    fn fit_within_keeps_the_ratio_and_never_exceeds_the_display() {
        assert_eq!(fit_within((1280, 720), (1920, 1080)), (1280, 720));
        assert_eq!(fit_within((1920, 1080), (1366, 768)), (1364, 768));
        // Layar 5:4: lebar yang membatasi.
        assert_eq!(fit_within((1920, 1080), (1280, 1024)), (1280, 720));
        // Area tinggi di layar lebar: tinggi yang membatasi.
        assert_eq!(fit_within((1000, 2000), (1920, 1080)), (540, 1080));
        assert_eq!(fit_within((1001, 601), (1920, 1080)), (1000, 600));
        for display in [
            (800, 600),
            (1366, 768),
            (2560, 1440),
            (3840, 2160),
            (1080, 1920),
        ] {
            for (w, h) in [(64, 64), (4096, 4096), (4096, 64), (64, 4096), (1921, 1081)] {
                let (fw, fh) = fit_within((w, h), display);
                assert!(fw <= display.0 && fh <= display.1, "{w}x{h} di {display:?}");
                assert_eq!((fw % 2, fh % 2), (0, 0));
                assert!(fw >= 2 && fh >= 2);
            }
        }
    }

    #[test]
    fn keep_ratio_rounds_to_the_nearest_pixel() {
        assert_eq!(keep_ratio(1920, (1280, 720)), 1080);
        assert_eq!(keep_ratio(1000, (16, 9)), 563);
        assert_eq!(keep_ratio(720, (720, 1280)), 1280);
        assert_eq!(
            keep_ratio(500, (0, 9)),
            4500,
            "rasio nol tidak membagi dengan nol"
        );
    }

    #[test]
    fn crop_is_centred_in_the_output_when_the_monitor_is_smaller() {
        assert_eq!(place_in_output((1280, 720), (1280, 720)), (0, 0));
        // Monitor 1366 × 768, Full HD dipilih: crop 1366 × 768 di tengah keluaran 1920 × 1080.
        let crop = crop_size(FollowSize::Fixed(1920, 1080), (1366, 768));
        assert_eq!(place_in_output(crop, (1920, 1080)), (276, 156));
    }

    #[test]
    fn cursor_positions_map_to_frame_pixels() {
        // Skala 100 %: stream = frame.
        assert_eq!(
            cursor_in_frame((100, 50), Some((1920, 1080)), (1920, 1080)),
            CursorPos::Inside(100.0, 50.0)
        );
        // Skala 125 % / 150 % / 200 %: mutter mengirim piksel fisik, ukuran stream = ukuran frame, jadi tetap.
        for (w, h) in [(1920, 1080), (2880, 1620), (3840, 2160)] {
            assert_eq!(
                cursor_in_frame((w as i32 - 1, 10), Some((w, h)), (w, h)),
                CursorPos::Inside(f64::from(w - 1), 10.0)
            );
        }
        // Frame disepakati lebih kecil dari ukuran stream portal: posisi diskalakan.
        assert_eq!(
            cursor_in_frame((1000, 500), Some((2000, 1000)), (1000, 500)),
            CursorPos::Inside(500.0, 250.0)
        );
        // Tanpa ukuran portal: apa adanya.
        assert_eq!(
            cursor_in_frame((7, 9), None, (1920, 1080)),
            CursorPos::Inside(7.0, 9.0)
        );
    }

    #[test]
    fn cursor_on_another_monitor_is_outside_and_the_area_stays_at_the_edge() {
        // Monitor kedua di kiri (koordinat negatif relatif monitor ini) dan di kanan.
        for pos in [(-300, 500), (2500, 500), (100, -40), (100, 1200)] {
            assert!(matches!(
                cursor_in_frame(pos, Some(FRAME), FRAME),
                CursorPos::Outside(..)
            ));
        }
        let mut f = Follower::new(FollowSize::Fixed(1280, 720), FRAME, (960.0, 540.0));
        let mut r = f.rect();
        for _ in 0..120 {
            r = f.update((-300.0, 500.0), 1.0 / 60.0);
        }
        assert_eq!(r.x, 0);
        assert!(inside(r, FRAME));
    }

    #[test]
    fn custom_sizes_are_validated_and_made_even() {
        assert_eq!(normalize_custom(801, 451), Ok((800, 450)));
        assert_eq!(normalize_custom(63, 400), Err(SizeError::TooSmall));
        assert_eq!(normalize_custom(9000, 400), Err(SizeError::TooLarge));
        // Bukan daftar ukuran yang diizinkan: ukuran apa pun di antara batas diterima apa adanya (genap).
        for (w, h) in [
            (500, 300),
            (900, 500),
            (1024, 768),
            (1366, 768),
            (1600, 900),
            (1732, 974),
            (64, 64),
            (5120, 2880),
            (8192, 4320),
        ] {
            assert_eq!(normalize_custom(w, h), Ok((w, h)));
        }
    }

    #[test]
    fn crop_never_exceeds_the_monitor() {
        assert_eq!(
            crop_size(FollowSize::Fixed(1920, 1080), (1366, 768)),
            (1366, 768)
        );
        assert_eq!(
            crop_size(FollowSize::Fixed(640, 360), (1366, 768)),
            (640, 360)
        );
        assert_eq!(crop_size(FollowSize::Fullscreen, (1365, 767)), (1364, 766));
    }

    #[test]
    fn starts_centered_on_the_cursor() {
        let f = Follower::new(FollowSize::Fixed(640, 360), FRAME, (960.0, 540.0));
        assert_eq!(
            f.rect(),
            CropRect {
                x: 640,
                y: 360,
                w: 640,
                h: 360
            }
        );
    }

    #[test]
    fn small_moves_inside_the_dead_zone_do_not_move_the_area() {
        let mut f = Follower::new(FollowSize::Fixed(640, 360), FRAME, (960.0, 540.0));
        let r = f.update((1040.0, 590.0), 1.0 / 30.0);
        assert_eq!((r.x, r.y), (640, 360));
    }

    #[test]
    fn follows_in_every_direction_and_settles() {
        for (dx, dy) in [(400.0, 0.0), (-400.0, 0.0), (0.0, 250.0), (0.0, -250.0)] {
            let mut f = Follower::new(FollowSize::Fixed(640, 360), FRAME, (960.0, 540.0));
            let cursor = (960.0 + dx, 540.0 + dy);
            let mut r = f.rect();
            for _ in 0..90 {
                r = f.update(cursor, 1.0 / 30.0);
            }
            let (cx, cy) = (f64::from(r.x) + 320.0, f64::from(r.y) + 180.0);
            assert!(
                (cursor.0 - cx).abs() <= 320.0 * DEAD_ZONE + 1.0,
                "{dx},{dy}: {r:?}"
            );
            assert!(
                (cursor.1 - cy).abs() <= 180.0 * DEAD_ZONE + 1.0,
                "{dx},{dy}: {r:?}"
            );
        }
    }

    #[test]
    fn a_far_jump_is_limited_per_frame() {
        let mut f = Follower::new(FollowSize::Fixed(640, 360), FRAME, (320.0, 540.0));
        let before = f.rect().x;
        let after = f.update((1900.0, 540.0), 1.0 / 30.0).x;
        let max = (MAX_SPEED * 640.0 / 30.0).ceil() as u32;
        assert!(
            after > before && after - before <= max,
            "{before} -> {after}"
        );
    }

    #[test]
    fn clamps_at_all_four_edges() {
        // (kursor, x yang diharapkan, y yang diharapkan); None = sumbu itu tidak diperiksa.
        type Case = ((f64, f64), Option<u32>, Option<u32>);
        let cases: [Case; 6] = [
            ((0.0, 540.0), Some(0), None),
            ((1919.0, 540.0), Some(1280), None),
            ((960.0, 0.0), None, Some(0)),
            ((960.0, 1079.0), None, Some(720)),
            ((0.0, 0.0), Some(0), Some(0)),
            ((1919.0, 1079.0), Some(1280), Some(720)),
        ];
        for (cursor, x, y) in cases {
            let mut f = Follower::new(FollowSize::Fixed(640, 360), FRAME, (960.0, 540.0));
            let mut r = f.rect();
            for _ in 0..120 {
                r = f.update(cursor, 1.0 / 30.0);
            }
            assert!(inside(r, FRAME), "{cursor:?}: {r:?}");
            assert!(x.is_none_or(|x| r.x == x), "{cursor:?}: {r:?}");
            assert!(y.is_none_or(|y| r.y == y), "{cursor:?}: {r:?}");
        }
    }

    #[test]
    fn never_leaves_the_frame_for_any_input() {
        let mut seed = 0x2545_f491_u64;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        for (w, h) in [(320, 240), (1280, 720), (1920, 1080), (2560, 1440)] {
            let mut f = Follower::new(FollowSize::Fixed(w, h), FRAME, (0.0, 0.0));
            for _ in 0..2000 {
                let c = (
                    (next() % 4000) as f64 - 1000.0,
                    (next() % 3000) as f64 - 1000.0,
                );
                let r = f.update(c, (next() % 100) as f64 / 1000.0);
                assert!(inside(r, FRAME), "{w}x{h}: {r:?}");
                assert_eq!((r.w, r.h), f.size());
            }
            let r = f.update((f64::NAN, f64::INFINITY), 0.03);
            assert!(inside(r, FRAME));
        }
    }
}
