//! Mendaftarkan Recco ke xdg-desktop-portal sebagai aplikasi host dengan app ID-nya.
//!
//! Aplikasi yang tidak berjalan di sandbox tidak punya app ID di mata portal kecuali proses itu diluncurkan
//! dari berkas `.desktop` (scope systemd `app-gnome-<id>-…`). Saat dijalankan dari terminal, GNOME lalu
//! menampilkan dialog berbagi layar dan indikator bilah atas tanpa nama aplikasi. `Registry.Register` (portal
//! 1.19+) mengikat koneksi D-Bus bersama milik ashpd ke app ID, sehingga GNOME memakai nama dan ikon dari
//! `<app-id>.desktop`. Panggilan ini harus mendahului panggilan portal lain pada koneksi yang sama; karena itu
//! setiap jalur portal memanggil [`ensure_registered`] lebih dulu.

use std::sync::{Once, OnceLock};
use std::time::Duration;

static APP_ID: OnceLock<String> = OnceLock::new();
static REGISTERED: Once = Once::new();

const TIMEOUT: Duration = Duration::from_secs(3);

/// Tetapkan app ID dan daftarkan di thread latar (tidak menahan startup UI).
pub fn register_host_app(app_id: &str) {
    if APP_ID.set(app_id.to_owned()).is_err() {
        return;
    }
    if let Err(e) = std::thread::Builder::new()
        .name("recco-portal-registry".into())
        .spawn(ensure_registered)
    {
        tracing::warn!(error = %e, "thread pendaftaran portal tidak dapat dibuat");
    }
}

/// Pastikan pendaftaran sudah dicoba sebelum panggilan portal pertama. Pemanggil serentak menunggu hasilnya.
/// Kegagalan hanya dicatat: portal tetap bekerja, hanya tanpa nama aplikasi di dialog GNOME.
pub(crate) fn ensure_registered() {
    REGISTERED.call_once(|| {
        let Some(id) = APP_ID.get() else {
            return;
        };
        let app_id = match ashpd::AppID::try_from(id.as_str()) {
            Ok(a) => a,
            Err(e) => {
                tracing::warn!(app_id = %id, error = %e, "app ID tidak sah untuk portal");
                return;
            }
        };
        let result = async_io::block_on(futures_lite::future::or(
            async { Some(ashpd::register_host_app(app_id).await) },
            async {
                async_io::Timer::after(TIMEOUT).await;
                None
            },
        ));
        match result {
            Some(Ok(())) => tracing::info!(app_id = %id, "terdaftar di portal sebagai aplikasi host"),
            Some(Err(e)) => {
                tracing::warn!(app_id = %id, error = %e, "pendaftaran aplikasi host ke portal gagal");
            }
            None => tracing::warn!(app_id = %id, "pendaftaran aplikasi host ke portal melewati batas waktu"),
        }
    });
}
