//! Pembacaan header gambar minimal (tanpa dependensi): untuk melaporkan dimensi screenshot yang benar-benar tersimpan.

use std::io::Read;
use std::path::Path;

/// Tanda tangan berkas PNG.
const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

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
}
