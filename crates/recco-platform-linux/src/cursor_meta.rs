//! Pembacaan meta SPA (`SPA_META_Header`, `SPA_META_Cursor`) dari byte mentah, dengan pemeriksaan batas. Tanpa
//! `unsafe`: `follow_capture` menyerahkan area meta sebagai slice sepanjang `spa_meta.size`.
//!
//! Tata letak (spa/buffer/meta.h, PipeWire 1.6.8, little-endian native):
//! - `spa_meta_header`  : flags u32, offset u32, pts i64, dts_offset i64, seq u64            (32 byte)
//! - `spa_meta_cursor`  : id u32, flags u32, position {i32,i32}, hotspot {i32,i32}, bitmap_offset u32 (28 byte)
//! - `spa_meta_bitmap`  : format u32, size {u32,u32}, stride i32, offset u32                (20 byte)
//!
//! Aturan dari header SPA:
//! - cursor.id == 0: tidak ada data kursor baru (posisi tidak berlaku).
//! - cursor.bitmap_offset == 0: tidak ada bitmap pada buffer ini; selain itu `spa_meta_bitmap` ada di offset itu,
//!   dihitung dari awal meta kursor.
//! - bitmap.format == 0: bitmap tidak berubah (pakai yang lama).
//! - bitmap.offset == 0: kursor tak terlihat; selain itu piksel ada di offset itu dari awal `spa_meta_bitmap`.

/// Ukuran `spa_meta_header`.
pub(crate) const HEADER_SIZE: usize = 32;
/// Ukuran `spa_meta_cursor`.
pub(crate) const CURSOR_SIZE: usize = 28;
/// Ukuran `spa_meta_bitmap`.
pub(crate) const BITMAP_SIZE: usize = 20;

/// `CURSOR_META_SIZE(w, h)` dari mutter/pipewiresrc: ruang meta untuk kursor dengan bitmap `w`x`h` RGBA.
pub(crate) const fn cursor_meta_size(w: usize, h: usize) -> usize {
    CURSOR_SIZE + BITMAP_SIZE + w * h * 4
}

fn u32_at(b: &[u8], o: usize) -> Option<u32> {
    Some(u32::from_ne_bytes(b.get(o..o + 4)?.try_into().ok()?))
}
fn i32_at(b: &[u8], o: usize) -> Option<i32> {
    Some(i32::from_ne_bytes(b.get(o..o + 4)?.try_into().ok()?))
}
fn i64_at(b: &[u8], o: usize) -> Option<i64> {
    Some(i64::from_ne_bytes(b.get(o..o + 8)?.try_into().ok()?))
}

/// Waktu frame dari compositor (CLOCK_MONOTONIC di mutter), hanya untuk statistik.
pub(crate) fn header_pts(b: &[u8]) -> Option<i64> {
    if b.len() < HEADER_SIZE {
        return None;
    }
    i64_at(b, 8)
}

/// Gambar kursor, baris rapat (stride = lebar × 4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CursorImage {
    /// Format video SPA (mis. RGBA).
    pub format: u32,
    pub w: u32,
    pub h: u32,
    pub pixels: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Bitmap {
    /// Buffer ini tidak membawa bitmap.
    Absent,
    /// Bitmap tidak berubah.
    Unchanged,
    /// Kursor tak terlihat (mis. disembunyikan aplikasi yang sedang mengetik atau memutar video).
    Invisible,
    Image(CursorImage),
    /// Struktur tidak sah (offset di luar meta dll.); diabaikan.
    Invalid(&'static str),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Cursor {
    /// 0 = tidak ada data kursor baru.
    pub id: u32,
    pub x: i32,
    pub y: i32,
    pub hot_x: i32,
    pub hot_y: i32,
    pub bitmap: Bitmap,
}

impl Cursor {
    /// `spa_meta_cursor_is_valid`.
    pub(crate) fn is_valid(&self) -> bool {
        self.id != 0
    }
}

/// Baca meta kursor dari seluruh area meta.
pub(crate) fn parse_cursor(b: &[u8]) -> Option<Cursor> {
    if b.len() < CURSOR_SIZE {
        return None;
    }
    let bitmap_offset = usize::try_from(u32_at(b, 24)?).ok()?;
    Some(Cursor {
        id: u32_at(b, 0)?,
        x: i32_at(b, 8)?,
        y: i32_at(b, 12)?,
        hot_x: i32_at(b, 16)?,
        hot_y: i32_at(b, 20)?,
        bitmap: parse_bitmap(b, bitmap_offset),
    })
}

fn parse_bitmap(b: &[u8], at: usize) -> Bitmap {
    if at == 0 {
        return Bitmap::Absent;
    }
    if at < CURSOR_SIZE {
        return Bitmap::Invalid("bitmap_offset di dalam struct kursor");
    }
    let Some(bm) = at.checked_add(BITMAP_SIZE).and_then(|end| b.get(at..end)) else {
        return Bitmap::Invalid("struct bitmap di luar meta");
    };
    let (Some(format), Some(w), Some(h), Some(stride), Some(offset)) = (
        u32_at(bm, 0),
        u32_at(bm, 4),
        u32_at(bm, 8),
        i32_at(bm, 12),
        u32_at(bm, 16),
    ) else {
        return Bitmap::Invalid("struct bitmap terpotong");
    };
    if format == 0 {
        return Bitmap::Unchanged;
    }
    if offset == 0 || w == 0 || h == 0 {
        return Bitmap::Invisible;
    }
    let (Ok(offset), Ok(w_us), Ok(h_us), Ok(stride)) = (
        usize::try_from(offset),
        usize::try_from(w),
        usize::try_from(h),
        usize::try_from(stride),
    ) else {
        return Bitmap::Invalid("stride negatif");
    };
    if offset < BITMAP_SIZE {
        return Bitmap::Invalid("offset piksel di dalam struct bitmap");
    }
    if w_us > 1024 || h_us > 1024 {
        return Bitmap::Invalid("bitmap terlalu besar");
    }
    let row = w_us * 4;
    if stride < row {
        return Bitmap::Invalid("stride lebih kecil dari lebar baris");
    }
    let start = at + offset;
    let need = stride * (h_us - 1) + row;
    let Some(px) = start.checked_add(need).and_then(|end| b.get(start..end)) else {
        return Bitmap::Invalid("piksel di luar meta");
    };
    let mut pixels = Vec::with_capacity(row * h_us);
    for r in 0..h_us {
        pixels.extend_from_slice(&px[r * stride..r * stride + row]);
    }
    Bitmap::Image(CursorImage {
        format,
        w,
        h,
        pixels,
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic)]
mod tests {
    use super::*;

    fn cursor_bytes(id: u32, x: i32, y: i32, bitmap_offset: u32) -> Vec<u8> {
        let mut v = Vec::new();
        for n in [id, 0] {
            v.extend_from_slice(&n.to_ne_bytes());
        }
        for n in [x, y, 3, 4] {
            v.extend_from_slice(&n.to_ne_bytes());
        }
        v.extend_from_slice(&bitmap_offset.to_ne_bytes());
        v
    }

    fn with_bitmap(
        format: u32,
        w: u32,
        h: u32,
        stride: i32,
        offset: u32,
        pixels: &[u8],
    ) -> Vec<u8> {
        let mut v = cursor_bytes(7, 100, 200, CURSOR_SIZE as u32);
        for n in [format, w, h] {
            v.extend_from_slice(&n.to_ne_bytes());
        }
        v.extend_from_slice(&stride.to_ne_bytes());
        v.extend_from_slice(&offset.to_ne_bytes());
        v.extend_from_slice(pixels);
        v
    }

    #[test]
    fn position_only() {
        let c = parse_cursor(&cursor_bytes(5, -12, 34, 0)).unwrap();
        assert!(c.is_valid());
        assert_eq!((c.x, c.y, c.hot_x, c.hot_y), (-12, 34, 3, 4));
        assert_eq!(c.bitmap, Bitmap::Absent);
    }

    #[test]
    fn missing_and_invalid_positions() {
        assert!(!parse_cursor(&cursor_bytes(0, 1, 1, 0)).unwrap().is_valid());
        assert_eq!(parse_cursor(&[0u8; 27]), None);
    }

    #[test]
    fn image_rows_are_packed_without_stride_padding() {
        let b = with_bitmap(
            8,
            2,
            2,
            12,
            BITMAP_SIZE as u32,
            &[
                1, 2, 3, 4, 5, 6, 7, 8, 0, 0, 0, 0, 9, 10, 11, 12, 13, 14, 15, 16,
            ],
        );
        let Bitmap::Image(img) = parse_cursor(&b).unwrap().bitmap else {
            panic!("bukan gambar");
        };
        assert_eq!((img.w, img.h), (2, 2));
        assert_eq!(img.pixels, (1..=16).collect::<Vec<u8>>());
    }

    #[test]
    fn unchanged_and_invisible() {
        assert_eq!(
            parse_cursor(&with_bitmap(0, 0, 0, 0, 0, &[]))
                .unwrap()
                .bitmap,
            Bitmap::Unchanged
        );
        assert_eq!(
            parse_cursor(&with_bitmap(8, 24, 24, 96, 0, &[]))
                .unwrap()
                .bitmap,
            Bitmap::Invisible
        );
    }

    #[test]
    fn hostile_offsets_never_read_out_of_bounds() {
        let v = with_bitmap(8, 64, 64, 256, BITMAP_SIZE as u32, &[0; 16]);
        assert!(matches!(
            parse_cursor(&v).unwrap().bitmap,
            Bitmap::Invalid(_)
        ));
        for off in [u32::MAX, 4] {
            assert!(matches!(
                parse_cursor(&cursor_bytes(1, 0, 0, off)).unwrap().bitmap,
                Bitmap::Invalid(_)
            ));
        }
        for (w, stride, n) in [(2, -8, 16), (4, 8, 32)] {
            assert!(matches!(
                parse_cursor(&with_bitmap(8, w, 2, stride, 20, &vec![0; n]))
                    .unwrap()
                    .bitmap,
                Bitmap::Invalid(_)
            ));
        }
    }

    #[test]
    fn header_pts() {
        let mut v = vec![0u8; 8];
        v.extend_from_slice(&123_456_789i64.to_ne_bytes());
        v.extend_from_slice(&[0u8; 16]);
        assert_eq!(super::header_pts(&v), Some(123_456_789));
        assert_eq!(super::header_pts(&v[..31]), None);
    }
}
