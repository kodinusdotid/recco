//! Pembacaan meta SPA dari byte mentah, dengan pemeriksaan batas. Tidak ada `unsafe` di modul ini.
//!
//! Tata letak (spa/buffer/meta.h, PipeWire 1.6.8, semua little-endian native):
//! - `spa_meta_header`  : flags u32, offset u32, pts i64, dts_offset i64, seq u64            (32 byte)
//! - `spa_meta_cursor`  : id u32, flags u32, position {i32,i32}, hotspot {i32,i32}, bitmap_offset u32 (28 byte)
//! - `spa_meta_bitmap`  : format u32, size {u32,u32}, stride i32, offset u32                (20 byte)
//!
//! Aturan dari header SPA:
//! - cursor.id == 0: tidak ada data kursor baru (posisi tidak berlaku).
//! - cursor.bitmap_offset == 0: tidak ada bitmap pada buffer ini; >= 28: `spa_meta_bitmap` ada di offset itu,
//!   dihitung dari awal meta kursor.
//! - bitmap.format == 0: tidak ada informasi bitmap baru (pakai yang lama).
//! - bitmap.offset == 0: kursor tak terlihat; >= 20: piksel ada di offset itu dari awal `spa_meta_bitmap`.

pub const HEADER_SIZE: usize = 32;
pub const CURSOR_SIZE: usize = 28;
pub const BITMAP_SIZE: usize = 20;

/// `CURSOR_META_SIZE(w, h)` dari pipewiresrc / mutter.
pub const fn cursor_meta_size(w: usize, h: usize) -> usize {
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
fn u64_at(b: &[u8], o: usize) -> Option<u64> {
    Some(u64::from_ne_bytes(b.get(o..o + 8)?.try_into().ok()?))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Header {
    pub flags: u32,
    pub pts: i64,
    pub dts_offset: i64,
    pub seq: u64,
}

pub fn parse_header(b: &[u8]) -> Option<Header> {
    if b.len() < HEADER_SIZE {
        return None;
    }
    Some(Header {
        flags: u32_at(b, 0)?,
        pts: i64_at(b, 8)?,
        dts_offset: i64_at(b, 16)?,
        seq: u64_at(b, 24)?,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bitmap {
    /// `bitmap_offset == 0`: buffer ini tidak membawa bitmap.
    Absent,
    /// `format == 0`: bitmap tidak berubah sejak sebelumnya.
    Unchanged,
    /// `offset == 0`: kursor tak terlihat (mis. disembunyikan aplikasi).
    Invisible { w: u32, h: u32 },
    /// Gambar kursor baru. `hash` = FNV-1a atas baris piksel (tanpa padding stride).
    Image {
        format: u32,
        w: u32,
        h: u32,
        stride: i32,
        hash: u64,
    },
    /// Struktur tidak sah (offset di luar meta dll.).
    Invalid(&'static str),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cursor {
    pub id: u32,
    pub flags: u32,
    pub x: i32,
    pub y: i32,
    pub hot_x: i32,
    pub hot_y: i32,
    pub bitmap: Bitmap,
}

impl Cursor {
    /// `spa_meta_cursor_is_valid`: id bukan 0.
    pub fn is_valid(&self) -> bool {
        self.id != 0
    }
}

/// Baca meta kursor dari seluruh area meta (`spa_meta.data`, panjang `spa_meta.size`).
pub fn parse_cursor(b: &[u8]) -> Option<Cursor> {
    if b.len() < CURSOR_SIZE {
        return None;
    }
    let bitmap_offset = u32_at(b, 24)? as usize;
    Some(Cursor {
        id: u32_at(b, 0)?,
        flags: u32_at(b, 4)?,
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
    if offset == 0 {
        return Bitmap::Invisible { w, h };
    }
    if (offset as usize) < BITMAP_SIZE {
        return Bitmap::Invalid("offset piksel di dalam struct bitmap");
    }
    let row = (w as usize).saturating_mul(4);
    if stride < 0 || (stride as usize) < row {
        return Bitmap::Invalid("stride lebih kecil dari lebar baris");
    }
    let start = at + offset as usize;
    let need = if h == 0 {
        0
    } else {
        (stride as usize)
            .saturating_mul(h as usize - 1)
            .saturating_add(row)
    };
    let Some(px) = start.checked_add(need).and_then(|end| b.get(start..end)) else {
        return Bitmap::Invalid("piksel di luar meta");
    };
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for r in 0..h as usize {
        let line = &px[r * stride as usize..r * stride as usize + row];
        for &byte in line {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
    }
    Bitmap::Image {
        format,
        w,
        h,
        stride,
        hash,
    }
}

#[cfg(test)]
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
    fn id_zero_is_invalid_and_short_meta_is_rejected() {
        assert!(!parse_cursor(&cursor_bytes(0, 1, 1, 0)).unwrap().is_valid());
        assert_eq!(parse_cursor(&[0u8; 27]), None);
    }

    #[test]
    fn image_hash_ignores_stride_padding() {
        let a = with_bitmap(
            8,
            2,
            2,
            8,
            BITMAP_SIZE as u32,
            &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16],
        );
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
        let (Bitmap::Image { hash: ha, w, h, .. }, Bitmap::Image { hash: hb, .. }) = (
            parse_cursor(&a).unwrap().bitmap,
            parse_cursor(&b).unwrap().bitmap,
        ) else {
            panic!("bukan gambar");
        };
        assert_eq!((w, h), (2, 2));
        assert_eq!(ha, hb);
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
            Bitmap::Invisible { w: 24, h: 24 }
        );
    }

    #[test]
    fn hostile_offsets_never_read_out_of_bounds() {
        // piksel diklaim 64x64 tetapi meta hanya berisi 16 byte piksel
        let v = with_bitmap(8, 64, 64, 256, BITMAP_SIZE as u32, &[0; 16]);
        assert!(matches!(
            parse_cursor(&v).unwrap().bitmap,
            Bitmap::Invalid(_)
        ));
        // offset bitmap jauh di luar meta, dan offset yang menimpa struct kursor
        assert!(matches!(
            parse_cursor(&cursor_bytes(1, 0, 0, u32::MAX))
                .unwrap()
                .bitmap,
            Bitmap::Invalid(_)
        ));
        assert!(matches!(
            parse_cursor(&cursor_bytes(1, 0, 0, 4)).unwrap().bitmap,
            Bitmap::Invalid(_)
        ));
        // stride negatif dan stride lebih kecil dari baris
        assert!(matches!(
            parse_cursor(&with_bitmap(8, 2, 2, -8, 20, &[0; 16]))
                .unwrap()
                .bitmap,
            Bitmap::Invalid(_)
        ));
        assert!(matches!(
            parse_cursor(&with_bitmap(8, 4, 2, 8, 20, &[0; 32]))
                .unwrap()
                .bitmap,
            Bitmap::Invalid(_)
        ));
    }

    #[test]
    fn header_fields() {
        let mut v = Vec::new();
        v.extend_from_slice(&2u32.to_ne_bytes());
        v.extend_from_slice(&0u32.to_ne_bytes());
        v.extend_from_slice(&123_456_789i64.to_ne_bytes());
        v.extend_from_slice(&0i64.to_ne_bytes());
        v.extend_from_slice(&42u64.to_ne_bytes());
        assert_eq!(
            parse_header(&v),
            Some(Header {
                flags: 2,
                pts: 123_456_789,
                dts_offset: 0,
                seq: 42
            })
        );
        assert_eq!(parse_header(&v[..31]), None);
    }
}
