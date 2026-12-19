//! Format berkas screenshot dan pembacaan header gambar minimal (tanpa dependensi): untuk melaporkan dimensi
//! screenshot yang benar-benar tersimpan dan memastikan isi berkas sesuai format yang dipilih.

use std::io::Read;
use std::path::Path;

/// Tanda tangan berkas PNG.
const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

/// Format berkas screenshot. JPG dan JPEG sama isinya; yang berbeda hanya akhiran nama berkas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ImageFormat {
    /// PNG, tanpa kehilangan detail. Bawaan.
    #[default]
    Png,
    /// JPEG dengan akhiran `.jpg`.
    Jpg,
    /// JPEG dengan akhiran `.jpeg`.
    Jpeg,
    /// GIF statis (paling banyak 256 warna).
    Gif,
    /// WebP tanpa kehilangan detail.
    Webp,
}

impl ImageFormat {
    /// Semua format, dalam urutan tampil.
    pub const ALL: [Self; 5] = [Self::Png, Self::Jpg, Self::Jpeg, Self::Gif, Self::Webp];

    /// ID di konfigurasi (`screenshot.format`).
    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpg => "jpg",
            Self::Jpeg => "jpeg",
            Self::Gif => "gif",
            Self::Webp => "webp",
        }
    }

    /// Format dari ID konfigurasi; ID yang tidak dikenal menjadi PNG agar screenshot tetap dapat disimpan.
    #[must_use]
    pub fn from_id(id: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|f| f.id().eq_ignore_ascii_case(id.trim()))
            .unwrap_or_default()
    }

    /// Akhiran nama berkas, tanpa titik.
    #[must_use]
    pub fn extension(self) -> &'static str {
        self.id()
    }

    /// Tipe MIME isi berkas.
    #[must_use]
    pub fn mime(self) -> &'static str {
        match self {
            Self::Png => "image/png",
            Self::Jpg | Self::Jpeg => "image/jpeg",
            Self::Gif => "image/gif",
            Self::Webp => "image/webp",
        }
    }

    /// Nama untuk pengguna.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Png => "PNG",
            Self::Jpg => "JPG",
            Self::Jpeg => "JPEG",
            Self::Gif => "GIF",
            Self::Webp => "WebP",
        }
    }

    /// Kualitasnya dapat diatur (kompresi yang membuang detail).
    #[must_use]
    pub fn has_quality(self) -> bool {
        matches!(self, Self::Jpg | Self::Jpeg)
    }
}

/// Kualitas JPEG bawaan (1..=100).
pub const DEFAULT_JPEG_QUALITY: u8 = 90;

/// Cara menyimpan screenshot: format dan kualitas (hanya dipakai format yang [`ImageFormat::has_quality`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImageExport {
    /// Format berkas.
    pub format: ImageFormat,
    /// Kualitas 1..=100.
    pub quality: u8,
}

impl Default for ImageExport {
    fn default() -> Self {
        Self {
            format: ImageFormat::Png,
            quality: DEFAULT_JPEG_QUALITY,
        }
    }
}

/// Format yang dikenali dari byte awal berkas (bukan dari namanya). JPEG selalu dilaporkan sebagai
/// [`ImageFormat::Jpeg`].
#[must_use]
pub fn sniff(head: &[u8]) -> Option<ImageFormat> {
    if head.starts_with(&PNG_SIGNATURE) {
        Some(ImageFormat::Png)
    } else if head.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some(ImageFormat::Jpeg)
    } else if head.starts_with(b"GIF87a") || head.starts_with(b"GIF89a") {
        Some(ImageFormat::Gif)
    } else if head.len() >= 12 && &head[..4] == b"RIFF" && &head[8..12] == b"WEBP" {
        Some(ImageFormat::Webp)
    } else {
        None
    }
}

/// Dimensi (lebar, tinggi) dari 24 byte pertama PNG (tanda tangan + chunk IHDR), atau `None` bila bukan PNG.
#[must_use]
pub fn png_size_from_header(h: &[u8]) -> Option<(u32, u32)> {
    if h.len() < 24 || h[..8] != PNG_SIGNATURE || &h[12..16] != b"IHDR" {
        return None;
    }
    let w = u32::from_be_bytes(h[16..20].try_into().ok()?);
    let ht = u32::from_be_bytes(h[20..24].try_into().ok()?);
    (w > 0 && ht > 0).then_some((w, ht))
}

/// Dimensi berkas PNG.
///
/// # Errors
/// Berkas tidak dapat dibaca atau bukan PNG.
pub fn png_size(path: &Path) -> Result<(u32, u32), String> {
    let mut h = [0u8; 24];
    std::fs::File::open(path)
        .and_then(|mut f| f.read_exact(&mut h))
        .map_err(|e| format!("berkas tidak dapat dibaca: {e}"))?;
    png_size_from_header(&h).ok_or_else(|| "bukan berkas PNG".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn header(w: u32, h: u32) -> Vec<u8> {
        let mut v = PNG_SIGNATURE.to_vec();
        v.extend_from_slice(&13u32.to_be_bytes());
        v.extend_from_slice(b"IHDR");
        v.extend_from_slice(&w.to_be_bytes());
        v.extend_from_slice(&h.to_be_bytes());
        v
    }

    #[test]
    fn reads_png_dimensions() {
        assert_eq!(
            png_size_from_header(&header(1920, 1080)),
            Some((1920, 1080))
        );
        assert_eq!(png_size_from_header(&header(0, 1080)), None);
        assert_eq!(png_size_from_header(b"GIF89a"), None);
        let mut jpeg = header(10, 10);
        jpeg[1] = b'X';
        assert_eq!(png_size_from_header(&jpeg), None);
    }

    #[test]
    fn formats_have_matching_extension_and_mime() {
        let table: Vec<_> = ImageFormat::ALL
            .iter()
            .map(|f| (f.id(), f.extension(), f.mime()))
            .collect();
        assert_eq!(
            table,
            [
                ("png", "png", "image/png"),
                ("jpg", "jpg", "image/jpeg"),
                ("jpeg", "jpeg", "image/jpeg"),
                ("gif", "gif", "image/gif"),
                ("webp", "webp", "image/webp"),
            ]
        );
        assert!(ImageFormat::Jpg.has_quality() && ImageFormat::Jpeg.has_quality());
        assert!(!ImageFormat::Png.has_quality() && !ImageFormat::Webp.has_quality());
    }

    #[test]
    fn unknown_ids_fall_back_to_png() {
        for f in ImageFormat::ALL {
            assert_eq!(ImageFormat::from_id(f.id()), f);
        }
        assert_eq!(ImageFormat::from_id("WEBP"), ImageFormat::Webp);
        assert_eq!(ImageFormat::from_id("bmp"), ImageFormat::Png);
        assert_eq!(ImageFormat::from_id(""), ImageFormat::Png);
    }

    #[test]
    fn sniffs_content_not_name() {
        assert_eq!(sniff(&header(1, 1)), Some(ImageFormat::Png));
        assert_eq!(sniff(&[0xFF, 0xD8, 0xFF, 0xE0]), Some(ImageFormat::Jpeg));
        assert_eq!(sniff(b"GIF89a\x01\x00"), Some(ImageFormat::Gif));
        assert_eq!(
            sniff(b"RIFF\x10\x00\x00\x00WEBPVP8L"),
            Some(ImageFormat::Webp)
        );
        assert_eq!(sniff(b"RIFF\x10\x00\x00\x00WAVE"), None);
        assert_eq!(sniff(b""), None);
    }
}
