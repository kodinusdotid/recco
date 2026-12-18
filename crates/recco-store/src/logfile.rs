//! Rotasi berkas log satu generasi.

use std::path::{Path, PathBuf};

use crate::StoreError;

/// Batas ukuran log sebelum dirotasi.
pub const MAX_LOG_BYTES: u64 = 5 * 1024 * 1024;

/// Path generasi lama (`recco.log.1`).
#[must_use]
pub fn rotated_path(log: &Path) -> PathBuf {
    let mut s = log.as_os_str().to_owned();
    s.push(".1");
    PathBuf::from(s)
}

/// Rotasi bila `log` lebih besar dari `max_bytes`. Mengembalikan `true` bila dirotasi.
pub fn rotate_if_larger(log: &Path, max_bytes: u64) -> Result<bool, StoreError> {
    match std::fs::metadata(log) {
        Ok(m) if m.len() > max_bytes => {
            let old = rotated_path(log);
            std::fs::rename(log, &old)
                .map_err(|e| StoreError::io(format!("merotasi log ke {}", old.display()), e))?;
            Ok(true)
        }
        Ok(_) => Ok(false),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(StoreError::io(format!("membaca {}", log.display()), e)),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn rotates_only_when_larger() {
        let d = tempfile::tempdir().unwrap();
        let log = d.path().join("recco.log");
        assert!(!rotate_if_larger(&log, 10).unwrap(), "tidak ada berkas");
        std::fs::write(&log, "0123456789").unwrap();
        assert!(!rotate_if_larger(&log, 10).unwrap(), "tepat di batas");
        std::fs::write(&log, "0123456789A").unwrap();
        assert!(rotate_if_larger(&log, 10).unwrap());
        assert!(!log.exists());
        assert_eq!(
            std::fs::read_to_string(rotated_path(&log)).unwrap(),
            "0123456789A"
        );
    }

    #[test]
    fn rotation_replaces_previous_generation() {
        let d = tempfile::tempdir().unwrap();
        let log = d.path().join("recco.log");
        std::fs::write(rotated_path(&log), "lama").unwrap();
        std::fs::write(&log, "baru-baru-baru").unwrap();
        assert!(rotate_if_larger(&log, 3).unwrap());
        assert_eq!(
            std::fs::read_to_string(rotated_path(&log)).unwrap(),
            "baru-baru-baru"
        );
    }
}
