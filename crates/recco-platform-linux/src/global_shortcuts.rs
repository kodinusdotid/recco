//! Pintasan di luar jendela lewat portal `org.freedesktop.portal.GlobalShortcuts` (GNOME 48+).
//!
//! Recco hanya mengusulkan tombol. GNOME menampilkan dialog persetujuan saat pertama kali dan pengguna dapat
//! mengganti tombolnya di sana; tombol yang benar-benar berlaku dilaporkan kembali lewat `Bound`. Tidak ada
//! jalur X11 atau penyadapan keyboard global.

use futures_lite::StreamExt as _;
use recco_platform::media::{GlobalShortcut, GlobalShortcutEvent, GlobalShortcutSession};
use recco_platform::{Receiver, Sender};

use crate::{host_app, portal};

/// Sesi aktif; drop = sesi portal ditutup dan pintasan dilepas.
struct Session {
    _stop: Sender<()>,
}

impl GlobalShortcutSession for Session {}

pub(crate) fn start(
    shortcuts: Vec<GlobalShortcut>,
    events: Sender<GlobalShortcutEvent>,
) -> Result<Box<dyn GlobalShortcutSession>, String> {
    let (stop_tx, stop_rx) = recco_platform::bounded::<()>(1);
    std::thread::Builder::new()
        .name("recco-shortcuts".into())
        .spawn(move || {
            async_io::block_on(async {
                if let Err(message) = run(&shortcuts, &events, stop_rx).await {
                    let _ = events.send(GlobalShortcutEvent::Failed(message)).await;
                }
            });
        })
        .map_err(|e| format!("Pintasan di luar jendela tidak dapat dimulai: {e}"))?;
    Ok(Box::new(Session { _stop: stop_tx }))
}

fn failed(message: &str, detail: &dyn std::fmt::Display) -> String {
    tracing::warn!(%detail, "{message}");
    message.to_owned()
}

async fn run(
    shortcuts: &[GlobalShortcut],
    events: &Sender<GlobalShortcutEvent>,
    stop: Receiver<()>,
) -> Result<(), String> {
    use ashpd::desktop::global_shortcuts::{GlobalShortcuts, NewShortcut};

    host_app::ensure_registered();
    let proxy = GlobalShortcuts::new().await.map_err(|e| {
        failed(
            "Sistem ini belum mendukung pintasan di luar jendela. Pintasan tetap berlaku saat jendela Recco aktif.",
            &e,
        )
    })?;
    let session = proxy
        .create_session(Default::default())
        .await
        .map_err(|e| {
            failed(
                "Pintasan di luar jendela tidak dapat dimulai. Coba lagi.",
                &e,
            )
        })?;
    let wanted: Vec<NewShortcut> = shortcuts
        .iter()
        .map(|s| {
            NewShortcut::new(s.id.as_str(), s.description.as_str())
                .preferred_trigger(s.trigger.as_deref())
        })
        .collect();
    let bound = proxy
        .bind_shortcuts(&session, &wanted, None, Default::default())
        .await
        .and_then(|r| r.response())
        .map_err(|e| match portal::map_error(e) {
            recco_platform::CaptureError::Cancelled => {
                "Pintasan di luar jendela tidak disetujui. Pintasan tetap berlaku saat jendela Recco aktif."
                    .to_owned()
            }
            other => failed(
                "Pintasan di luar jendela tidak dapat dipasang. Pintasan tetap berlaku saat jendela Recco aktif.",
                &other,
            ),
        })?;
    let list = bound
        .shortcuts()
        .iter()
        .map(|s| (s.id().to_owned(), s.trigger_description().to_owned()))
        .collect::<Vec<_>>();
    tracing::info!(shortcuts = ?list, "pintasan di luar jendela aktif");
    if events.send(GlobalShortcutEvent::Bound(list)).await.is_err() {
        return Ok(());
    }

    let mut activated = proxy.receive_activated().await.map_err(|e| {
        failed(
            "Pintasan di luar jendela tidak dapat dipantau. Coba lagi.",
            &e,
        )
    })?;
    // Recco hanya membuka satu sesi pintasan pada koneksi ini; ID asing diabaikan.
    let known: Vec<&str> = shortcuts.iter().map(|s| s.id.as_str()).collect();
    loop {
        let next = futures_lite::future::or(async { Some(activated.next().await) }, async {
            // Pemilik sesi (UI) melepas sesi: `recv` gagal saat pengirimnya di-drop.
            let _ = stop.recv().await;
            None
        })
        .await;
        match next {
            Some(Some(a)) if known.contains(&a.shortcut_id()) => {
                if events
                    .send(GlobalShortcutEvent::Activated(a.shortcut_id().to_owned()))
                    .await
                    .is_err()
                {
                    break;
                }
            }
            Some(Some(_)) => {}
            Some(None) | None => break,
        }
    }
    if let Err(e) = session.close().await {
        tracing::debug!(error = %e, "sesi pintasan sudah tertutup");
    }
    tracing::info!("pintasan di luar jendela dilepas");
    Ok(())
}
