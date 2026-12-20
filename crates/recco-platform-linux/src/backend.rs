//! `CaptureBackend` untuk Linux dan siklus hidup sesinya.

use std::os::fd::{AsRawFd, OwnedFd};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use futures_lite::StreamExt;
use futures_lite::future::{or, pending};
use gst::prelude::*;
use recco_platform::{
    CaptureBackend, CaptureCounters, CaptureError, CaptureEvent, CaptureParams, CaptureSession,
    CaptureStats, CaptureStatus, EndReason, Receiver, Sender,
};

use crate::portal;
use recco_gst::pipeline::{PipelineSpec, assemble};

/// Dari mana stream berasal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// Portal ScreenCast: pengguna memilih lewat dialog (jalur produk).
    Portal,
    /// Node PipeWire yang sudah ada (tanpa portal). Hanya untuk uji dengan monitor virtual; BUKAN bukti capture portal.
    PipeWireNode(u32),
}

/// Hasil probe kemampuan.
#[derive(Debug, Clone)]
pub struct ProbeInfo {
    /// Versi GStreamer runtime.
    pub gstreamer_version: String,
    /// Elemen yang wajib ada tetapi tidak ditemukan.
    pub missing_elements: Vec<String>,
}

/// Backend capture Linux.
#[derive(Debug)]
pub struct LinuxCaptureBackend {
    source: Source,
    info: ProbeInfo,
    first_frame_timeout: Duration,
}

const REQUIRED: [&str; 7] = [
    "pipewiresrc",
    "queue",
    "videoconvert",
    "videorate",
    "videoscale",
    "capsfilter",
    "appsink",
];
/// Batas menunggu frame pertama setelah pipeline dimulai (pipewiresrc menunggu tanpa batas pada node yang tidak ada).
const DEFAULT_FIRST_FRAME_TIMEOUT: Duration = Duration::from_secs(10);
const STOP_JOIN_TIMEOUT: Duration = Duration::from_secs(5);
const EVENT_SEND_TIMEOUT: Duration = Duration::from_secs(2);

impl LinuxCaptureBackend {
    /// Periksa GStreamer dan elemen yang dibutuhkan. `Err` berisi alasan yang dapat ditampilkan (PLAT-02).
    pub fn probe(source: Source) -> Result<Self, String> {
        gst::init().map_err(|e| format!("GStreamer tidak dapat diinisialisasi: {e}"))?;
        let missing: Vec<String> = REQUIRED
            .iter()
            .filter(|n| gst::ElementFactory::find(n).is_none())
            .map(|n| (*n).to_string())
            .collect();
        let info = ProbeInfo {
            gstreamer_version: gst::version_string().to_string(),
            missing_elements: missing,
        };
        if !info.missing_elements.is_empty() {
            return Err(format!(
                "elemen GStreamer tidak ditemukan: {}",
                info.missing_elements.join(", ")
            ));
        }
        Ok(Self {
            source,
            info,
            first_frame_timeout: DEFAULT_FIRST_FRAME_TIMEOUT,
        })
    }

    /// Ubah batas waktu frame pertama.
    #[must_use]
    pub fn with_first_frame_timeout(mut self, d: Duration) -> Self {
        self.first_frame_timeout = d;
        self
    }

    /// Info probe.
    #[must_use]
    pub fn info(&self) -> &ProbeInfo {
        &self.info
    }
}

impl CaptureBackend for LinuxCaptureBackend {
    fn start(
        &self,
        params: CaptureParams,
        events: Sender<CaptureEvent>,
    ) -> Result<Box<dyn CaptureSession>, CaptureError> {
        let (stop_tx, stop_rx) = recco_platform::signal_channel();
        let counters = Arc::new(CaptureCounters::default());
        let thread_counters = Arc::clone(&counters);
        let source = self.source;
        let first_frame_timeout = self.first_frame_timeout;
        let handle = std::thread::Builder::new()
            .name("recco-capture".into())
            .spawn(move || {
                let final_event = async_io::block_on(run(
                    source,
                    params,
                    events.clone(),
                    stop_rx,
                    thread_counters,
                    first_frame_timeout,
                ));
                // Kejadian akhir selalu dikirim (dengan batas waktu agar tidak menggantung bila UI sudah pergi).
                async_io::block_on(send_event(&events, final_event));
            })
            .map_err(|e| CaptureError::Internal(format!("thread capture gagal dibuat: {e}")))?;
        Ok(Box::new(LinuxSession {
            stop_tx,
            handle: Some(handle),
            counters,
        }))
    }
}

struct LinuxSession {
    stop_tx: Sender<()>,
    handle: Option<JoinHandle<()>>,
    counters: Arc<CaptureCounters>,
}

impl CaptureSession for LinuxSession {
    fn stop(&mut self) {
        let _ = self.stop_tx.try_send(());
        self.stop_tx.close();
        let Some(handle) = self.handle.take() else {
            return;
        };
        let deadline = Instant::now() + STOP_JOIN_TIMEOUT;
        while !handle.is_finished() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
        }
        if handle.is_finished() {
            if handle.join().is_err() {
                tracing::error!("thread capture berakhir dengan panic");
            }
        } else {
            tracing::warn!(
                "thread capture tidak berhenti dalam {:?}; dilepas",
                STOP_JOIN_TIMEOUT
            );
        }
    }

    fn stats(&self) -> CaptureStats {
        self.counters.snapshot()
    }
}

impl Drop for LinuxSession {
    fn drop(&mut self) {
        self.stop();
    }
}

async fn send_event(tx: &Sender<CaptureEvent>, ev: CaptureEvent) {
    let sent = or(async { tx.send(ev).await.is_ok() }, async {
        async_io::Timer::after(EVENT_SEND_TIMEOUT).await;
        false
    })
    .await;
    if !sent {
        tracing::debug!("kejadian tidak terkirim (UI tidak menerima)");
    }
}

enum Wake {
    Stop,
    PortalClosed,
    Eos,
    PipelineError(String),
    NoFrames,
}

/// Menjalankan seluruh sesi dan SELALU membersihkan sebelum kembali. Mengembalikan kejadian terakhir.
async fn run(
    source: Source,
    params: CaptureParams,
    tx: Sender<CaptureEvent>,
    stop_rx: Receiver<()>,
    counters: Arc<CaptureCounters>,
    first_frame_timeout: Duration,
) -> CaptureEvent {
    let mut res = Resources::default();
    let outcome = drive(
        source,
        &params,
        &tx,
        &stop_rx,
        counters,
        first_frame_timeout,
        &mut res,
    )
    .await;
    res.cleanup().await;
    match outcome {
        Ok(reason) => CaptureEvent::Ended(reason),
        Err(e) => CaptureEvent::Failed(e),
    }
}

/// Sumber daya yang harus dilepas, apa pun hasilnya.
#[derive(Default)]
struct Resources {
    pipeline: Option<gst::Pipeline>,
    session: Option<ashpd::desktop::Session<ashpd::desktop::screencast::Screencast>>,
    fd: Option<OwnedFd>,
}

impl Resources {
    async fn cleanup(&mut self) {
        if let Some(p) = self.pipeline.take()
            && let Err(e) = p.set_state(gst::State::Null)
        {
            tracing::warn!(error = %e, "pipeline tidak dapat di-Null");
        }
        if let Some(s) = self.session.take() {
            let closed = or(async { Some(s.close().await) }, async {
                async_io::Timer::after(Duration::from_secs(2)).await;
                None
            })
            .await;
            match closed {
                Some(Ok(())) => tracing::debug!("sesi portal ditutup"),
                Some(Err(e)) => {
                    tracing::debug!(error = %e, "Close sesi portal gagal (mungkin sudah ditutup)")
                }
                None => tracing::warn!("Close sesi portal melewati batas waktu"),
            }
        }
        self.fd = None;
    }
}

async fn drive(
    source: Source,
    params: &CaptureParams,
    tx: &Sender<CaptureEvent>,
    stop_rx: &Receiver<()>,
    counters: Arc<CaptureCounters>,
    first_frame_timeout: Duration,
    res: &mut Resources,
) -> Result<EndReason, CaptureError> {
    let src = gst::ElementFactory::make("pipewiresrc")
        .name("src")
        .build()
        .map_err(|e| CaptureError::Pipeline(format!("pipewiresrc: {e}")))?;

    let mut portal_closed = None;
    match source {
        Source::Portal => {
            send_event(tx, CaptureEvent::Status(CaptureStatus::AwaitingSelection)).await;
            let (proxy, session) = portal::create_session().await?;
            // Aliran sinyal Closed didaftarkan sebelum dialog agar penutupan oleh pengguna tidak terlewat.
            let session = &*res.session.insert(session);
            portal_closed = session.receive_closed().await.ok();
            let chosen = or(
                async { Some(portal::choose(&proxy, session, params.cursor).await) },
                async {
                    let _ = stop_rx.recv().await;
                    None
                },
            )
            .await;
            let Some(chosen) = chosen else {
                return Ok(EndReason::UserStopped);
            };
            let chosen = chosen?;
            tracing::info!(node = chosen.node_id, size = ?chosen.size, "sumber dipilih lewat portal");
            let fd = portal::open_remote(&proxy, session).await?;
            src.set_property("fd", fd.as_raw_fd());
            src.set_property("path", chosen.node_id.to_string());
            res.fd = Some(fd);
        }
        Source::PipeWireNode(id) => {
            tracing::warn!(
                node = id,
                "memakai node PipeWire langsung (tanpa portal; hanya untuk uji)"
            );
            src.set_property("path", id.to_string());
            src.set_property("target-object", id.to_string());
            // Tanpa fd portal, pipewiresrc tersambung ke daemon global; bila node tidak ada, WirePlumber
            // jatuh ke sumber video default (mis. kamera internal). Jangan pernah mengizinkan fallback itu.
            src.set_property(
                "stream-properties",
                gst::Structure::builder("props")
                    .field("node.dont-fallback", true)
                    .field("node.dont-reconnect", true)
                    .build(),
            );
        }
    }
    send_event(tx, CaptureEvent::Status(CaptureStatus::Connecting)).await;

    src.set_property("do-timestamp", true);
    // Layar statis tetap menghasilkan frame berkala sehingga pratinjau tidak tampak beku dan frame pertama pasti tiba.
    src.set_property("keepalive-time", 1000i32);

    let spec = PipelineSpec::from(params);
    let pipeline =
        assemble(&src, &spec, tx.clone(), Arc::clone(&counters)).map_err(CaptureError::Pipeline)?;
    let bus = pipeline
        .bus()
        .ok_or_else(|| CaptureError::Pipeline("pipeline tanpa bus".into()))?;
    let pipeline = res.pipeline.insert(pipeline);
    pipeline
        .set_state(gst::State::Playing)
        .map_err(|e| CaptureError::Pipeline(format!("tidak dapat memulai: {e}")))?;

    let mut bus_stream = bus.stream();
    let wake = or(
        or(
            or(
                async {
                    let _ = stop_rx.recv().await;
                    Wake::Stop
                },
                async {
                    match portal_closed.as_mut() {
                        Some(s) => {
                            let _ = s.next().await;
                            Wake::PortalClosed
                        }
                        None => pending().await,
                    }
                },
            ),
            async {
                let deadline = Instant::now() + first_frame_timeout;
                loop {
                    let s = counters.snapshot();
                    if s.frames_sent + s.frames_dropped > 0 {
                        return pending::<Wake>().await;
                    }
                    if Instant::now() >= deadline {
                        return Wake::NoFrames;
                    }
                    async_io::Timer::after(Duration::from_millis(100)).await;
                }
            },
        ),
        async {
            while let Some(msg) = bus_stream.next().await {
                match msg.view() {
                    gst::MessageView::Eos(_) => return Wake::Eos,
                    gst::MessageView::Error(e) => {
                        return Wake::PipelineError(format!(
                            "{} ({})",
                            e.error(),
                            e.debug().unwrap_or_default()
                        ));
                    }
                    _ => {}
                }
            }
            Wake::Eos
        },
    )
    .await;

    match wake {
        Wake::Stop => Ok(EndReason::UserStopped),
        Wake::PortalClosed => Ok(EndReason::SourceClosed),
        Wake::Eos => Ok(EndReason::StreamEnded),
        Wake::PipelineError(e) => Err(CaptureError::Pipeline(e)),
        Wake::NoFrames => Err(CaptureError::Pipeline(format!(
            "tidak ada frame dalam {} detik setelah stream dimulai",
            first_frame_timeout.as_secs()
        ))),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;
    use recco_platform::event_channel;

    /// Node yang tidak ada: sesi harus gagal dengan `Failed` sebagai kejadian terakhir, tanpa menggantung, dan bersih.
    #[test]
    fn nonexistent_node_fails_cleanly_with_terminal_event() {
        let Ok(backend) = LinuxCaptureBackend::probe(Source::PipeWireNode(u32::MAX - 1))
            .map(|b| b.with_first_frame_timeout(Duration::from_millis(1500)))
        else {
            // Lingkungan tanpa elemen yang dibutuhkan: probe sendiri sudah menjadi hasil yang sah.
            return;
        };
        let (tx, rx) = event_channel();
        let started = Instant::now();
        let mut session = backend.start(CaptureParams::default(), tx).unwrap();
        let mut last = None;
        while started.elapsed() < Duration::from_secs(10) {
            match rx.recv_blocking() {
                Ok(CaptureEvent::Frame(_)) => {}
                Ok(ev @ (CaptureEvent::Failed(_) | CaptureEvent::Ended(_))) => {
                    last = Some(ev);
                    break;
                }
                Ok(CaptureEvent::Status(_)) => {}
                Err(_) => break,
            }
        }
        session.stop();
        assert!(
            matches!(last, Some(CaptureEvent::Failed(CaptureError::Pipeline(_)))),
            "diharapkan Failed(Pipeline), dapat {last:?}"
        );
        assert!(started.elapsed() < Duration::from_secs(10));
        assert!(
            rx.try_recv().is_err() && rx.is_closed() || rx.is_empty(),
            "tidak ada kejadian setelah kejadian akhir"
        );
    }

    #[test]
    fn stop_is_idempotent_and_drop_safe() {
        let Ok(backend) = LinuxCaptureBackend::probe(Source::PipeWireNode(u32::MAX - 1)) else {
            return;
        };
        let (tx, _rx) = event_channel();
        let mut s = backend.start(CaptureParams::default(), tx).unwrap();
        s.stop();
        s.stop();
        drop(s);
    }
}
