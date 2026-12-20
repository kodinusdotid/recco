//! Tautan keluar Recco, semuanya diturunkan dari `repository` di `Cargo.toml` (satu sumber). Tautan dibuka oleh
//! peramban lewat sistem; Recco sendiri tidak membuka koneksi jaringan.

/// Daftar laporan masalah (GitHub Issues).
pub(crate) const ISSUES: &str = concat!(env!("CARGO_PKG_REPOSITORY"), "/issues");

/// Formulir laporan galat baru. Nama template sama dengan `.github/ISSUE_TEMPLATE/bug_report.yml`.
pub(crate) const NEW_BUG_REPORT: &str = concat!(
    env!("CARGO_PKG_REPOSITORY"),
    "/issues/new?template=bug_report.yml"
);

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    const REPOSITORY: &str = env!("CARGO_PKG_REPOSITORY");

    #[test]
    fn tracker_urls_come_from_the_repository() {
        assert!(
            REPOSITORY.starts_with("https://github.com/"),
            "{REPOSITORY}"
        );
        assert!(!REPOSITORY.ends_with('/'));
        assert_eq!(ISSUES, format!("{REPOSITORY}/issues"));
        assert!(NEW_BUG_REPORT.starts_with(ISSUES));
        assert!(NEW_BUG_REPORT.ends_with("/issues/new?template=bug_report.yml"));
    }

    #[test]
    fn template_named_in_the_url_exists() {
        let template = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../.github/ISSUE_TEMPLATE/bug_report.yml"
        );
        let text = std::fs::read_to_string(template).unwrap();
        assert!(text.contains("name:"), "template tanpa nama");
        let (_, name) = NEW_BUG_REPORT.rsplit_once("template=").unwrap();
        assert!(template.ends_with(name));
    }
}
