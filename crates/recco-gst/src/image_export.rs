//! Simpan screenshot dalam format pilihan pengguna. Sumbernya selalu PNG (dari portal atau dari frame Sekitar
//! Tetikus); format lain dienkode ulang di memori dulu, lalu ditulis, sehingga encoder yang gagal tidak meninggalkan
//! berkas setengah jadi.

use std::io::{Cursor, Write};
use std::path::Path;

use image::codecs::gif::GifEncoder;
use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::PngEncoder;
use image::codecs::webp::WebPEncoder;
use image::{DynamicImage, ExtendedColorType, ImageEncoder, RgbImage};
use recco_core::image::{ImageExport, ImageFormat, png_size_from_header};

/// Sisi terpanjang yang dapat disimpan WebP.
const WEBP_MAX_SIDE: u32 = 16_383;
/// Kecepatan kuantisasi warna GIF (1 = paling teliti, 30 = paling cepat). 10 = bawaan pustaka `gif`.
const GIF_SPEED: i32 = 10;

fn failed(message: String, detail: &dyn std::fmt::Display) -> String {
    tracing::warn!(%detail, "{message}");
    message
}

/// Enkode `png` (isi berkas PNG) ke format `export` dan tulis ke `dest`. Mengembalikan dimensi gambar yang
/// tersimpan; dimensi tidak pernah diubah.
///
/// # Errors
/// Pesan untuk pengguna bila gambar tidak dapat dibaca, dienkode, atau ditulis.
pub fn save(png: &[u8], dest: &Path, export: ImageExport) -> Result<(u32, u32), String> {
    let (bytes, size) = encode(png, export)?;
    if let Some(dir) = dest.parent() {
        std::fs::create_dir_all(dir).map_err(|e| {
            failed(
                "Folder screenshot tidak dapat dibuat. Pilih folder lain di halaman Keluaran."
                    .into(),
                &e,
            )
        })?;
    }
    write_new(dest, &bytes).map_err(|e| {
        failed(
            "Screenshot tidak dapat disimpan ke folder screenshot. Periksa ruang kosong dan izin foldernya."
                .into(),
            &e,
        )
    })?;
    tracing::info!(
        dest = %dest.display(),
        format = export.format.id(),
        mime = export.format.mime(),
        width = size.0,
        height = size.1,
        bytes = bytes.len(),
        "screenshot disimpan"
    );
    Ok(size)
}

/// Tulis berkas baru; menolak berkas atau symlink yang sudah ada.
fn write_new(dest: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut f = std::fs::File::create_new(dest)?;
    f.write_all(bytes).inspect_err(|_| {
        let _ = std::fs::remove_file(dest);
    })
}

/// Isi berkas dalam format `export` dan dimensinya.
pub fn encode(png: &[u8], export: ImageExport) -> Result<(Vec<u8>, (u32, u32)), String> {
    let format = export.format;
    // PNG dari sumber disalin apa adanya: tanpa enkode ulang, transparansi dan metadata tetap utuh.
    if format == ImageFormat::Png
        && let Some(size) = png_size_from_header(png)
    {
        return Ok((png.to_vec(), size));
    }
    let img = image::load_from_memory(png).map_err(|e| {
        failed(
            "Screenshot tidak dapat dibaca untuk disimpan. Coba lagi.".into(),
            &e,
        )
    })?;
    let (w, h) = (img.width(), img.height());
    let encode_failed = |e: &dyn std::fmt::Display| {
        failed(
            format!(
                "Screenshot tidak dapat disimpan sebagai {}. Pilih format lain di halaman Keluaran.",
                format.label()
            ),
            e,
        )
    };
    let mut out = Cursor::new(Vec::new());
    match format {
        ImageFormat::Png => {
            let rgba = img.to_rgba8();
            PngEncoder::new(&mut out)
                .write_image(&rgba, w, h, ExtendedColorType::Rgba8)
                .map_err(|e| encode_failed(&e))?;
        }
        ImageFormat::Jpg | ImageFormat::Jpeg => {
            let quality = export.quality.clamp(1, 100);
            JpegEncoder::new_with_quality(&mut out, quality)
                .write_image(&flatten(&img), w, h, ExtendedColorType::Rgb8)
                .map_err(|e| encode_failed(&e))?;
        }
        ImageFormat::Gif => {
            let rgba = img.to_rgba8();
            let mut enc = GifEncoder::new_with_speed(&mut out, GIF_SPEED);
            enc.encode(&rgba, w, h, ExtendedColorType::Rgba8)
                .map_err(|e| encode_failed(&e))?;
        }
        ImageFormat::Webp => {
            if w > WEBP_MAX_SIDE || h > WEBP_MAX_SIDE {
                return Err(failed(
                    format!(
                        "Screenshot {w} × {h} terlalu besar untuk WebP (paling besar {WEBP_MAX_SIDE} piksel per sisi). \
                         Pilih PNG di halaman Keluaran."
                    ),
                    &"batas WebP",
                ));
            }
            // Tanpa kehilangan detail: teks dan garis antarmuka tetap tajam.
            let enc = WebPEncoder::new_lossless(&mut out);
            if img.color().has_alpha() {
                enc.write_image(&img.to_rgba8(), w, h, ExtendedColorType::Rgba8)
            } else {
                enc.write_image(&img.to_rgb8(), w, h, ExtendedColorType::Rgb8)
            }
            .map_err(|e| encode_failed(&e))?;
        }
    }
    Ok((out.into_inner(), (w, h)))
}

/// JPEG tidak punya transparansi: piksel transparan ditumpuk di atas putih, bukan dibiarkan menjadi hitam.
fn flatten(img: &DynamicImage) -> RgbImage {
    if !img.color().has_alpha() {
        return img.to_rgb8();
    }
    let rgba = img.to_rgba8();
    RgbImage::from_fn(img.width(), img.height(), |x, y| {
        let [r, g, b, a] = rgba.get_pixel(x, y).0;
        let over = |c: u8| {
            let c = u32::from(c) * u32::from(a) + 255 * (255 - u32::from(a));
            u8::try_from((c + 127) / 255).unwrap_or(u8::MAX)
        };
        image::Rgb([over(r), over(g), over(b)])
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;
    use image::{ImageReader, Rgba, RgbaImage};
    use recco_core::image::sniff;

    /// Gambar uji: gradien dengan teks-tiruan garis tajam, ukuran ganjil agar tidak ada pembulatan diam-diam.
    fn source(w: u32, h: u32, alpha: bool) -> Vec<u8> {
        let img = RgbaImage::from_fn(w, h, |x, y| {
            let line = x % 17 == 0 || y % 13 == 0;
            let a = if alpha && x < w / 4 { 0 } else { 255 };
            if line {
                Rgba([250, 250, 250, a])
            } else {
                Rgba([(x * 255 / w) as u8, (y * 255 / h) as u8, 90, a])
            }
        });
        let mut out = Cursor::new(Vec::new());
        PngEncoder::new(&mut out)
            .write_image(&img, w, h, ExtendedColorType::Rgba8)
            .unwrap();
        out.into_inner()
    }

    fn decode(bytes: &[u8]) -> DynamicImage {
        ImageReader::new(Cursor::new(bytes))
            .with_guessed_format()
            .unwrap()
            .decode()
            .unwrap()
    }

    fn export(format: ImageFormat) -> ImageExport {
        ImageExport {
            format,
            quality: 90,
        }
    }

    #[test]
    fn every_format_encodes_real_content_with_same_dimensions() {
        let png = source(201, 97, false);
        for format in ImageFormat::ALL {
            let (bytes, size) = encode(&png, export(format)).unwrap();
            assert_eq!(size, (201, 97), "{format:?}");
            let expected = match format {
                ImageFormat::Jpg => ImageFormat::Jpeg,
                f => f,
            };
            assert_eq!(sniff(&bytes), Some(expected), "isi berkas {format:?}");
            let back = decode(&bytes);
            assert_eq!((back.width(), back.height()), (201, 97), "{format:?}");
        }
    }

    #[test]
    fn png_source_is_copied_untouched() {
        let png = source(33, 21, true);
        let (bytes, _) = encode(&png, export(ImageFormat::Png)).unwrap();
        assert_eq!(bytes, png);
    }

    #[test]
    fn lossless_formats_keep_pixels_and_transparency() {
        let png = source(64, 40, true);
        let original = decode(&png).to_rgba8();
        let (webp, _) = encode(&png, export(ImageFormat::Webp)).unwrap();
        assert_eq!(
            decode(&webp).to_rgba8(),
            original,
            "WebP tanpa kehilangan detail"
        );

        let (gif, _) = encode(&png, export(ImageFormat::Gif)).unwrap();
        let gif = decode(&gif).to_rgba8();
        assert_eq!(
            gif.get_pixel(1, 1).0[3],
            0,
            "piksel transparan tetap transparan"
        );
        assert_eq!(gif.get_pixel(60, 30).0[3], 255);
    }

    #[test]
    fn jpeg_quality_changes_size_and_transparency_becomes_white() {
        let png = source(160, 120, true);
        let at = |quality| {
            encode(
                &png,
                ImageExport {
                    format: ImageFormat::Jpg,
                    quality,
                },
            )
            .unwrap()
            .0
        };
        let (low, high) = (at(40), at(95));
        assert!(low.len() < high.len(), "{} >= {}", low.len(), high.len());
        let px = decode(&high).to_rgb8().get_pixel(5, 60).0;
        assert!(
            px.iter().all(|c| *c > 235),
            "transparan menjadi putih: {px:?}"
        );
    }

    #[test]
    fn oversized_webp_is_refused_with_a_reason() {
        let img = RgbaImage::new(WEBP_MAX_SIDE + 1, 1);
        let mut png = Cursor::new(Vec::new());
        PngEncoder::new(&mut png)
            .write_image(&img, WEBP_MAX_SIDE + 1, 1, ExtendedColorType::Rgba8)
            .unwrap();
        let err = encode(png.get_ref(), export(ImageFormat::Webp)).unwrap_err();
        assert!(err.contains("terlalu besar untuk WebP"), "{err}");
    }

    #[test]
    fn unreadable_source_is_an_error_not_a_file() {
        let dir = std::env::temp_dir().join(format!("recco-export-{}", std::process::id()));
        let dest = dir.join("x.jpg");
        let err = save(b"bukan gambar", &dest, export(ImageFormat::Jpg)).unwrap_err();
        assert!(err.contains("tidak dapat dibaca"), "{err}");
        assert!(!dest.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn save_writes_file_with_selected_encoding() {
        let dir = std::env::temp_dir().join(format!("recco-export-ok-{}", std::process::id()));
        let png = source(50, 30, false);
        for format in ImageFormat::ALL {
            let dest = dir.join(format!("shot.{}", format.extension()));
            assert_eq!(save(&png, &dest, export(format)).unwrap(), (50, 30));
            let head = std::fs::read(&dest).unwrap();
            let expected = if format == ImageFormat::Jpg {
                ImageFormat::Jpeg
            } else {
                format
            };
            assert_eq!(sniff(&head), Some(expected));
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
