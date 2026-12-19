//! Operasi piksel mode Sekitar Tetikus, tanpa `unsafe` dan tanpa PipeWire: salin area dari frame monitor ke frame
//! keluaran, lalu gambar kursor di atasnya. Diuji dengan buffer buatan.

use pipewire::spa::param::video::VideoFormat;
use recco_core::follow::CropRect;

/// Posisi byte kanal dalam satu piksel 32 bit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Layout {
    pub r: usize,
    pub g: usize,
    pub b: usize,
    /// Kanal alfa (hanya untuk gambar kursor).
    pub a: usize,
}

/// Format frame monitor yang diterima: nama format GStreamer dan posisi kanal.
pub(crate) fn frame_format(spa: u32) -> Option<(&'static str, Layout)> {
    let l = |r, g, b, a| Layout { r, g, b, a };
    Some(match spa {
        x if x == VideoFormat::BGRx.as_raw() => ("BGRx", l(2, 1, 0, 3)),
        x if x == VideoFormat::BGRA.as_raw() => ("BGRA", l(2, 1, 0, 3)),
        x if x == VideoFormat::RGBx.as_raw() => ("RGBx", l(0, 1, 2, 3)),
        x if x == VideoFormat::RGBA.as_raw() => ("RGBA", l(0, 1, 2, 3)),
        x if x == VideoFormat::xRGB.as_raw() => ("xRGB", l(1, 2, 3, 0)),
        x if x == VideoFormat::ARGB.as_raw() => ("ARGB", l(1, 2, 3, 0)),
        _ => return None,
    })
}

/// Format gambar kursor dari mutter.
pub(crate) fn cursor_format(spa: u32) -> Option<Layout> {
    let l = |r, g, b, a| Layout { r, g, b, a };
    Some(match spa {
        x if x == VideoFormat::RGBA.as_raw() => l(0, 1, 2, 3),
        x if x == VideoFormat::BGRA.as_raw() => l(2, 1, 0, 3),
        x if x == VideoFormat::ARGB.as_raw() => l(1, 2, 3, 0),
        x if x == VideoFormat::ABGR.as_raw() => l(3, 2, 1, 0),
        _ => return None,
    })
}

/// Salin `rect` dari frame sumber ke frame keluaran pada posisi `at`. `false` bila ada yang di luar batas (frame
/// dilewati, tidak ada akses di luar slice).
pub(crate) fn copy_viewport(
    src: &[u8],
    src_stride: usize,
    rect: CropRect,
    dst: &mut [u8],
    dst_stride: usize,
    at: (u32, u32),
) -> bool {
    let (x, y, w, h) = (
        rect.x as usize,
        rect.y as usize,
        rect.w as usize,
        rect.h as usize,
    );
    let (ax, ay) = (at.0 as usize, at.1 as usize);
    let row = w * 4;
    for r in 0..h {
        let s = (y + r) * src_stride + x * 4;
        let d = (ay + r) * dst_stride + ax * 4;
        let (Some(from), Some(to)) = (src.get(s..s + row), dst.get_mut(d..d + row)) else {
            return false;
        };
        to.copy_from_slice(from);
    }
    true
}

/// Gambar kursor (alfa premultiplied, seperti dari mutter) dengan sudut kiri atas di `pos` (piksel keluaran; boleh
/// di luar frame, bagian yang keluar dipotong).
#[allow(clippy::too_many_arguments)]
pub(crate) fn blend_cursor(
    dst: &mut [u8],
    dst_stride: usize,
    out: (u32, u32),
    dl: Layout,
    img: &[u8],
    img_size: (u32, u32),
    il: Layout,
    pos: (i64, i64),
) {
    let (iw, ih) = (i64::from(img_size.0), i64::from(img_size.1));
    let (ow, oh) = (i64::from(out.0), i64::from(out.1));
    for iy in 0..ih {
        let oy = pos.1 + iy;
        if oy < 0 || oy >= oh {
            continue;
        }
        for ix in 0..iw {
            let ox = pos.0 + ix;
            if ox < 0 || ox >= ow {
                continue;
            }
            let (Ok(si), Ok(di)) = (
                usize::try_from((iy * iw + ix) * 4),
                usize::try_from(oy * i64::try_from(dst_stride).unwrap_or(0) + ox * 4),
            ) else {
                continue;
            };
            let (Some(s), Some(d)) = (img.get(si..si + 4), dst.get_mut(di..di + 4)) else {
                continue;
            };
            let a = u32::from(s[il.a]);
            if a == 0 {
                continue;
            }
            let inv = 255 - a;
            for (sc, dc) in [(il.r, dl.r), (il.g, dl.g), (il.b, dl.b)] {
                let v = u32::from(s[sc]) + (u32::from(d[dc]) * inv + 127) / 255;
                d[dc] = u8::try_from(v.min(255)).unwrap_or(255);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(w: usize, h: usize) -> Vec<u8> {
        // Byte 0 = x mod 256, byte 1 = y mod 256: setiap piksel dapat dikenali.
        let mut v = vec![0u8; w * h * 4];
        for y in 0..h {
            for x in 0..w {
                let i = (y * w + x) * 4;
                v[i] = (x % 256) as u8;
                v[i + 1] = (y % 256) as u8;
            }
        }
        v
    }

    #[test]
    fn copies_exactly_the_rectangle() {
        let src = frame(64, 32);
        let mut dst = vec![0u8; 16 * 8 * 4];
        let r = CropRect {
            x: 40,
            y: 20,
            w: 16,
            h: 8,
        };
        assert!(copy_viewport(&src, 64 * 4, r, &mut dst, 16 * 4, (0, 0)));
        assert_eq!((dst[0], dst[1]), (40, 20));
        let last = (7 * 16 + 15) * 4;
        assert_eq!((dst[last], dst[last + 1]), (55, 27));
    }

    #[test]
    fn copy_into_a_larger_output_leaves_black_borders() {
        let src = frame(8, 4);
        let mut dst = vec![0u8; 12 * 8 * 4];
        let r = CropRect {
            x: 0,
            y: 0,
            w: 8,
            h: 4,
        };
        assert!(copy_viewport(&src, 32, r, &mut dst, 48, (2, 2)));
        assert_eq!(&dst[0..4], &[0, 0, 0, 0]);
        let first = (2 * 12 + 2) * 4;
        assert_eq!((dst[first], dst[first + 1]), (0, 0));
        let p = (2 * 12 + 3) * 4;
        assert_eq!(dst[p], 1);
    }

    #[test]
    fn out_of_bounds_rectangles_are_refused_without_panicking() {
        let src = frame(8, 4);
        let mut dst = vec![0u8; 8 * 4 * 4];
        let r = CropRect {
            x: 4,
            y: 2,
            w: 8,
            h: 4,
        };
        assert!(!copy_viewport(&src, 32, r, &mut dst, 32, (0, 0)));
    }

    #[test]
    fn cursor_is_blended_and_clipped_at_edges() {
        let bgrx = frame_format(VideoFormat::BGRx.as_raw()).map(|f| f.1);
        let rgba = cursor_format(VideoFormat::RGBA.as_raw());
        let (Some(dl), Some(il)) = (bgrx, rgba) else {
            unreachable!("format dasar dikenal");
        };
        // 2x2: merah opak, transparan, putih setengah (premultiplied 128), hijau opak.
        let img = [
            255, 0, 0, 255, 0, 0, 0, 0, 128, 128, 128, 128, 0, 255, 0, 255,
        ];
        let mut dst = vec![100u8; 4 * 4 * 4];
        blend_cursor(&mut dst, 16, (4, 4), dl, &img, (2, 2), il, (-1, 3));
        // Hanya kolom ix=1 dan baris iy=0 yang masuk: piksel (0,3) = kursor (1,0) = transparan -> tetap 100.
        assert_eq!(&dst[(3 * 4) * 4..(3 * 4) * 4 + 3], &[100, 100, 100]);
        let mut dst = vec![100u8; 4 * 4 * 4];
        blend_cursor(&mut dst, 16, (4, 4), dl, &img, (2, 2), il, (0, 0));
        // Merah opak di BGRx: B=0, G=0, R=255.
        assert_eq!(&dst[0..3], &[0, 0, 255]);
        // Setengah putih di atas 100: 128 + 100 * 127 / 255 = 178.
        assert_eq!(dst[16], 178);
        assert_eq!(&dst[20..23], &[0, 255, 0]);
    }

    #[test]
    fn unknown_formats_are_rejected() {
        assert!(frame_format(VideoFormat::I420.as_raw()).is_none());
        assert!(cursor_format(VideoFormat::BGRx.as_raw()).is_none());
    }
}
