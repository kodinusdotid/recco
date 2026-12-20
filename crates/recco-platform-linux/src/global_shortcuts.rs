//! Pintasan di luar jendela lewat portal `org.freedesktop.portal.GlobalShortcuts` (GNOME 48+), ADR-0005.
//!
//! Satu sesi portal seumur aplikasi. Recco hanya mengusulkan tombol; sistem menampilkan dialog persetujuan saat
//! pertama kali, pengguna dapat mengganti tombolnya di sana atau di pengaturan sistem, dan tombol yang berlaku
//! dilaporkan kembali lewat `Bound` (juga setelah `ShortcutsChanged`). Akhir sesi yang tidak diminta dilaporkan sebagai
//! `Ended`. Tidak ada jalur X11 atau penyadapan keyboard global.
//!
//! **BELUM DIUJI** di sesi GNOME nyata (bukti: `docs/evidence/shortcuts/README.md`).

use std::str::FromStr as _;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use ashpd::desktop::global_shortcuts::{GlobalShortcuts, NewShortcut, Shortcut};
use ashpd::{WindowIdentifier, WindowIdentifierType};
use futures_lite::StreamExt as _;
use futures_lite::future::or;
use recco_platform::media::{GlobalShortcut, GlobalShortcutEvent, GlobalShortcutSession};
use recco_platform::{Receiver, Sender};

use crate::{host_app, portal};

/// Jeda sebelum satu-satunya percobaan ulang otomatis (layanan portal yang baru dimulai ulang).
const RETRY_DELAY: Duration = Duration::from_secs(1);

/// Versi antarmuka yang punya `ConfigureShortcuts`.
const CONFIGURE_VERSION: u32 = 2;

/// Perintah dari pemilik sesi (UI) ke thread portal.
enum Cmd {
    Rebind(Vec<GlobalShortcut>),
    Configure(Option<String>),
}

/// Sesi aktif. Drop = saluran perintah tertutup, thread menutup sesi portal dan pintasan dilepas.
struct Session {
    cmd: Sender<Cmd>,
    version: Arc<AtomicU32>,
}

impl GlobalShortcutSession for Session {
    fn rebind(&self, shortcuts: Vec<GlobalShortcut>) {
        if self.cmd.try_send(Cmd::Rebind(shortcuts)).is_err() {
            tracing::debug!("pengikatan ulang diabaikan: sesi pintasan sudah selesai");
        }
    }

    fn configure(&self, parent: Option<String>) -> Result<(), String> {
        if self.version.load(Ordering::Relaxed) < CONFIGURE_VERSION {
            return Err(
                "Sistem ini tidak menyediakan dialog pengaturan pintasan. Ubah tombolnya di pengaturan keyboard sistem."
                    .to_owned(),
            );
        }
        self.cmd
            .try_send(Cmd::Configure(parent))
            .map_err(|_| "Pintasan di luar jendela sedang tidak aktif. Coba lagi.".to_owned())
    }
}

pub(crate) fn start(
    shortcuts: Vec<GlobalShortcut>,
    parent: Option<String>,
    events: Sender<GlobalShortcutEvent>,
) -> Result<Box<dyn GlobalShortcutSession>, String> {
    let (cmd_tx, cmd_rx) = recco_platform::bounded::<Cmd>(8);
    let version = Arc::new(AtomicU32::new(0));
    let v = Arc::clone(&version);
    std::thread::Builder::new()
        .name("recco-shortcuts".into())
        .spawn(move || {
            async_io::block_on(async {
                let end = run(shortcuts, parent, &events, cmd_rx, &v).await;
                let ev = match end {
                    End::Closed => None,
                    End::Failed(m) => Some(GlobalShortcutEvent::Failed(m)),
                    End::Ended(m) => Some(GlobalShortcutEvent::Ended(m)),
                };
                if let Some(ev) = ev {
                    let _ = events.send(ev).await;
                }
            });
            tracing::debug!("thread pintasan selesai");
        })
        .map_err(|e| format!("Pintasan di luar jendela tidak dapat dimulai: {e}"))?;
    Ok(Box::new(Session {
        cmd: cmd_tx,
        version,
    }))
}

/// Cara sesi berakhir.
enum End {
    /// Pemilik melepas sesi (atau penerima kejadian hilang): tidak ada yang perlu dilaporkan.
    Closed,
    /// Gagal atau ditolak.
    Failed(String),
    /// Berakhir sendiri.
    Ended(String),
}

fn failed(message: &str, detail: &dyn std::fmt::Display) -> String {
    tracing::warn!(%detail, "{message}");
    message.to_owned()
}

/// Identitas jendela berformat portal (`wayland:<handle>`, `x11:<xid>`); teks yang tidak sah diabaikan.
fn window_identifier(parent: Option<&str>) -> Option<WindowIdentifier> {
    let p = parent?;
    match WindowIdentifierType::from_str(p) {
        Ok(t) => Some(WindowIdentifier::from(t)),
        Err(e) => {
            tracing::debug!(error = %e, "identitas jendela diabaikan");
            None
        }
    }
}

fn new_shortcuts(shortcuts: &[GlobalShortcut]) -> Vec<NewShortcut> {
    shortcuts
        .iter()
        .map(|s| {
            NewShortcut::new(s.id.as_str(), s.description.as_str())
                .preferred_trigger(s.trigger.as_deref())
        })
        .collect()
}

/// `(id, tombol menurut sistem)` untuk aksi Recco saja.
fn bound_list(shortcuts: &[Shortcut], known: &[String]) -> Vec<(String, String)> {
    shortcuts
        .iter()
        .filter(|s| known.iter().any(|k| k == s.id()))
        .map(|s| (s.id().to_owned(), s.trigger_description().to_owned()))
        .collect()
}

/// Satu percobaan ulang setelah jeda, untuk layanan portal yang baru dimulai ulang. Tidak ada loop tanpa batas.
async fn once_more<T, E: std::fmt::Display, F: Future<Output = Result<T, E>>>(
    what: &str,
    mut f: impl FnMut() -> F,
) -> Result<T, E> {
    match f().await {
        Ok(v) => Ok(v),
        Err(e) => {
            tracing::info!(error = %e, "{what} gagal; dicoba sekali lagi");
            async_io::Timer::after(RETRY_DELAY).await;
            f().await
        }
    }
}

async fn run(
    mut shortcuts: Vec<GlobalShortcut>,
    parent: Option<String>,
    events: &Sender<GlobalShortcutEvent>,
    cmd: Receiver<Cmd>,
    version: &AtomicU32,
) -> End {
    host_app::ensure_registered();
    let proxy = match once_more("koneksi portal pintasan", GlobalShortcuts::new).await {
        Ok(p) => p,
        Err(e) => {
            return End::Failed(failed(
                "Sistem ini belum mendukung pintasan di luar jendela. Pintasan tetap berlaku saat jendela Recco aktif.",
                &e,
            ));
        }
    };
    version.store(proxy.version(), Ordering::Relaxed);
    tracing::info!(version = proxy.version(), "portal pintasan tersedia");
    if events
        .send(GlobalShortcutEvent::Ready {
            version: proxy.version(),
        })
        .await
        .is_err()
    {
        return End::Closed;
    }
    let session = match once_more("sesi portal pintasan", || {
        proxy.create_session(Default::default())
    })
    .await
    {
        Ok(s) => s,
        Err(e) => {
            return End::Failed(failed(
                "Pintasan di luar jendela tidak dapat dimulai. Coba lagi.",
                &e,
            ));
        }
    };
    // Langganan dibuat sebelum BindShortcuts agar aktivasi pertama tidak terlewat.
    let (activated, changed, closed) = match (
        proxy.receive_activated().await,
        proxy.receive_shortcuts_changed().await,
        session.receive_closed().await,
    ) {
        (Ok(a), Ok(c), Ok(x)) => (a, c, x),
        (Err(e), _, _) | (_, Err(e), _) | (_, _, Err(e)) => {
            let _ = session.close().await;
            return End::Failed(failed(
                "Pintasan di luar jendela tidak dapat dipantau. Coba lagi.",
                &e,
            ));
        }
    };
    let mut activated = Box::pin(activated);
    let mut changed = Box::pin(changed);
    let mut closed = Box::pin(closed);
    let ident = window_identifier(parent.as_deref());

    let mut need_bind = true;
    let end = loop {
        if need_bind {
            need_bind = false;
            let known: Vec<String> = shortcuts.iter().map(|s| s.id.clone()).collect();
            let result = proxy
                .bind_shortcuts(
                    &session,
                    &new_shortcuts(&shortcuts),
                    ident.as_ref(),
                    Default::default(),
                )
                .await
                .and_then(|r| r.response());
            let list = match result {
                Ok(bound) => bound_list(bound.shortcuts(), &known),
                Err(e) => {
                    break End::Failed(match portal::map_error(e) {
                        recco_platform::CaptureError::Cancelled => {
                            "Pintasan di luar jendela tidak disetujui. Pintasan tetap berlaku saat jendela Recco aktif."
                                .to_owned()
                        }
                        other => failed(
                            "Pintasan di luar jendela tidak dapat dipasang. Pintasan tetap berlaku saat jendela Recco aktif.",
                            &other,
                        ),
                    });
                }
            };
            tracing::info!(shortcuts = ?list, "pintasan di luar jendela terpasang");
            if events.send(GlobalShortcutEvent::Bound(list)).await.is_err() {
                break End::Closed;
            }
        }

        enum Next {
            Activated(Option<String>),
            Changed(Option<Vec<(String, String)>>),
            Closed,
            Cmd(Option<Cmd>),
        }
        let known: Vec<String> = shortcuts.iter().map(|s| s.id.clone()).collect();
        let next = or(
            or(
                async {
                    Next::Activated(activated.next().await.map(|a| a.shortcut_id().to_owned()))
                },
                async {
                    Next::Changed(
                        changed
                            .next()
                            .await
                            .map(|c| bound_list(c.shortcuts(), &known)),
                    )
                },
            ),
            or(
                async {
                    let _ = closed.next().await;
                    Next::Closed
                },
                // Pemilik sesi (UI) melepas sesi: `recv` gagal saat pengirimnya di-drop.
                async { Next::Cmd(cmd.recv().await.ok()) },
            ),
        )
        .await;
        match next {
            Next::Activated(Some(id)) => {
                // Recco hanya membuka satu sesi pada koneksi ini; ID asing diabaikan. Hanya ID aksi yang dicatat.
                if known.contains(&id) {
                    tracing::info!(%id, "pintasan di luar jendela ditekan");
                    if events
                        .send(GlobalShortcutEvent::Activated(id))
                        .await
                        .is_err()
                    {
                        break End::Closed;
                    }
                }
            }
            Next::Changed(Some(list)) => {
                tracing::info!(shortcuts = ?list, "tombol pintasan diubah sistem");
                if events.send(GlobalShortcutEvent::Bound(list)).await.is_err() {
                    break End::Closed;
                }
            }
            Next::Activated(None) | Next::Changed(None) => {
                break End::Ended(
                    "Pintasan di luar jendela terputus dari sistem. Tekan Coba lagi di halaman Pintasan.".to_owned(),
                );
            }
            Next::Closed => {
                break End::Ended(
                    "Sistem menutup pintasan di luar jendela. Tekan Coba lagi di halaman Pintasan."
                        .to_owned(),
                );
            }
            Next::Cmd(Some(Cmd::Rebind(list))) => {
                tracing::info!("pintasan diikat ulang pada sesi yang sama");
                shortcuts = list;
                need_bind = true;
            }
            Next::Cmd(Some(Cmd::Configure(p))) => {
                let id = window_identifier(p.as_deref());
                if let Err(e) = proxy
                    .configure_shortcuts(&session, id.as_ref(), Default::default())
                    .await
                {
                    tracing::warn!(error = %e, "dialog pengaturan pintasan sistem tidak dapat dibuka");
                }
            }
            Next::Cmd(None) => break End::Closed,
        }
    };
    if let Err(e) = session.close().await {
        tracing::debug!(error = %e, "sesi pintasan sudah tertutup");
    }
    tracing::info!("pintasan di luar jendela dilepas");
    end
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn window_identifiers_in_portal_format_are_accepted() {
        assert!(window_identifier(Some("wayland:abc123")).is_some());
        assert!(window_identifier(Some("x11:4a00007")).is_some());
        assert!(window_identifier(Some("bukan-identitas")).is_none());
        assert!(window_identifier(None).is_none());
    }
}
