//! Sumber rekaman Linux untuk perekam `recco_gst::recorder`: portal ScreenCast → `pipewiresrc` (atau pembaca
//! Sekitar Tetikus), audio `pipewiresrc`, dan evdev untuk keystroke.

use std::os::fd::{AsRawFd, OwnedFd};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use futures_lite::StreamExt;
use futures_lite::future::or;
use gst::prelude::*;
use recco_gst::keystroke_overlay::KeyReader;
use recco_gst::recorder::{
    AudioInput, Cancel, ClosedSignal, LastFrame, Role, Sources, VideoBackend, capture_failed,
    failed, follow_out, send,
};
use recco_platform::Sender;
use recco_platform::media::{RecordingEvent, RecordingRequest, SourceKind};

use crate::follow_capture::{self, FollowConfig, FollowTarget};
use crate::portal;

/// Rencana Sekitar Tetikus: dipakai setelah pipeline berjalan.
struct FollowPlan {
    target: FollowTarget,
    stream_size: Option<(u32, u32)>,
    out: (u32, u32),
    fps: u32,
    draw_cursor: bool,
}

/// Sumber video lewat dialog portal (jalur produk).
pub(crate) struct PortalVideo {
    kind: SourceKind,
    session: OnceLock<ashpd::desktop::Session<ashpd::desktop::screencast::Screencast>>,
    /// fd remote PipeWire dan node yang dipilih.
    stream: Mutex<Option<(OwnedFd, u32)>>,
    follow: Mutex<Option<FollowPlan>>,
}

impl PortalVideo {
    pub(crate) fn new(kind: SourceKind) -> Self {
        Self {
            kind,
            session: OnceLock::new(),
            stream: Mutex::new(None),
            follow: Mutex::new(None),
        }
    }
}

impl VideoBackend for PortalVideo {
    async fn open<'s>(
        &'s self,
        req: &RecordingRequest,
        tx: &Sender<RecordingEvent>,
        cancel: Cancel<'_>,
    ) -> Result<Option<ClosedSignal<'s>>, RecordingEvent> {
        let kind = self.kind;
        send(tx, RecordingEvent::AwaitingSelection).await;
        let (proxy, session) = portal::create_session()
            .await
            .map_err(|e| capture_failed(&e))?;
        let session = self.session.get_or_init(|| session);
        let closed = session
            .receive_closed()
            .await
            .ok()
            .map(|s| Box::pin(s.map(|_| ())) as ClosedSignal<'s>);
        let types = match kind {
            SourceKind::Monitor | SourceKind::Region | SourceKind::FollowMouse => {
                portal::SourceType::MONITOR
            }
            SourceKind::Window => portal::SourceType::WINDOW,
        };
        // Sekitar Tetikus butuh posisi kursor: mode Metadata (kursor tidak digambar mutter; Recco
        // menggambarnya sendiri bila diminta, jadi tidak pernah ganda).
        let cursor_mode = if kind == SourceKind::FollowMouse {
            portal::CursorMode::METADATA
        } else {
            portal::cursor_mode(req.cursor)
        };
        let chosen = or(
            async { Some(portal::choose_sources(&proxy, session, cursor_mode, types).await) },
            async {
                cancel.wait().await;
                None
            },
        )
        .await;
        let Some(chosen) = chosen else {
            return Err(failed("Perekaman dibatalkan.", None, true));
        };
        let chosen = chosen.map_err(|e| capture_failed(&e))?;
        tracing::info!(node = chosen.node_id, size = ?chosen.size, ?kind, "sumber rekaman dipilih lewat portal");
        let fd = portal::open_remote(&proxy, session)
            .await
            .map_err(|e| capture_failed(&e))?;
        if kind == SourceKind::FollowMouse {
            let stream_size = chosen
                .size
                .and_then(|(w, h)| Some((u32::try_from(w).ok()?, u32::try_from(h).ok()?)));
            // Area tidak pernah lebih besar dari layar yang dipilih (bisa lebih kecil dari layar terbesar yang
            // dipakai UI): diperkecil dengan rasio tetap, bukan diisi pinggiran hitam.
            let out = follow_out(req.follow_size, stream_size);
            if out != req.follow_size {
                tracing::info!(chosen = ?req.follow_size, ?stream_size, ?out, "area Sekitar Tetikus diperkecil agar muat di layar");
            }
            let plan = Some(FollowPlan {
                target: FollowTarget::Node(chosen.node_id),
                stream_size,
                out,
                fps: req.fps.clamp(1, 240),
                draw_cursor: req.cursor,
            });
            if let Ok(mut g) = self.follow.lock() {
                *g = plan;
            }
        }
        if let Ok(mut g) = self.stream.lock() {
            *g = Some((fd, chosen.node_id));
        }
        Ok(closed)
    }

    fn make(&self) -> Result<gst::Element, String> {
        let g = self.stream.lock().map_err(|e| e.to_string())?;
        let Some((fd, node)) = g.as_ref() else {
            return Err("sesi portal belum dibuka".to_owned());
        };
        let s = gst::ElementFactory::make("pipewiresrc")
            .name("vsrc")
            .build()
            .map_err(|e| format!("elemen pipewiresrc tidak tersedia: {e}"))?;
        // pipewiresrc menduplikasi fd; fd asli tetap milik sesi.
        s.set_property("fd", fd.as_raw_fd());
        s.set_property("path", node.to_string());
        s.set_property("do-timestamp", true);
        s.set_property("keepalive-time", 1000i32);
        // Salin tiap frame di sumber: antrean dan `videorate` tidak menahan buffer PipeWire. Bila habis, compositor
        // melewati frame.
        recco_gst::discovery::set_if(&s, "always-copy", "true");
        Ok(s)
    }

    fn uses_appsrc(&self) -> bool {
        self.follow.lock().is_ok_and(|g| g.is_some())
    }

    fn start_appsrc(
        &self,
        appsrc: gst_app::AppSrc,
        last: LastFrame,
    ) -> Result<Box<dyn Send>, String> {
        let plan = self
            .follow
            .lock()
            .map_err(|e| e.to_string())?
            .take()
            .ok_or("Sekitar Tetikus tidak disiapkan")?;
        // fd sesi diduplikasi; aslinya tetap milik sesi.
        let fd = self
            .stream
            .lock()
            .map_err(|e| e.to_string())?
            .as_ref()
            .ok_or("fd PipeWire sesi tidak ada")?
            .0
            .try_clone()
            .map_err(|e| format!("fd PipeWire: {e}"))?;
        start_follow(Some(fd), plan, appsrc, last)
    }

    async fn close(&mut self) {
        if let Some(s) = self.session.take() {
            let _ = or(async { s.close().await.ok() }, async {
                async_io::Timer::after(Duration::from_secs(2)).await;
                None
            })
            .await;
        }
        if let Ok(mut g) = self.stream.lock() {
            *g = None;
        }
    }
}

fn start_follow(
    fd: Option<OwnedFd>,
    plan: FollowPlan,
    appsrc: gst_app::AppSrc,
    last: LastFrame,
) -> Result<Box<dyn Send>, String> {
    let cfg = FollowConfig {
        last_frame: last,
        target: plan.target,
        stream_size: plan.stream_size,
        out: plan.out,
        fps: plan.fps,
        draw_cursor: plan.draw_cursor,
    };
    follow_capture::start(fd, cfg, appsrc).map(|f| Box::new(f) as Box<dyn Send>)
}

/// Sekitar Tetikus dari node video uji lokal bernama ini (uji otomatis; bukan layar, tanpa portal).
#[cfg(test)]
pub(crate) struct FollowTestVideo {
    name: String,
    plan: Mutex<Option<FollowPlan>>,
}

#[cfg(test)]
impl FollowTestVideo {
    pub(crate) fn new(name: String) -> Self {
        Self {
            name,
            plan: Mutex::new(None),
        }
    }
}

#[cfg(test)]
impl VideoBackend for FollowTestVideo {
    async fn open<'s>(
        &'s self,
        req: &RecordingRequest,
        _tx: &Sender<RecordingEvent>,
        _cancel: Cancel<'_>,
    ) -> Result<Option<ClosedSignal<'s>>, RecordingEvent> {
        *self
            .plan
            .lock()
            .map_err(|e| failed(e.to_string(), None, false))? = Some(FollowPlan {
            target: FollowTarget::Name(self.name.clone()),
            stream_size: None,
            out: (req.follow_size.0.max(2) & !1, req.follow_size.1.max(2) & !1),
            fps: req.fps.clamp(1, 240),
            draw_cursor: req.cursor,
        });
        Ok(None)
    }

    fn make(&self) -> Result<gst::Element, String> {
        Err("sumber uji Sekitar Tetikus hanya lewat appsrc".to_owned())
    }

    fn uses_appsrc(&self) -> bool {
        true
    }

    fn start_appsrc(
        &self,
        appsrc: gst_app::AppSrc,
        last: LastFrame,
    ) -> Result<Box<dyn Send>, String> {
        let plan = self
            .plan
            .lock()
            .map_err(|e| e.to_string())?
            .take()
            .ok_or("sumber uji belum dibuka")?;
        // Uji: sambungan PipeWire biasa tanpa fd portal.
        start_follow(None, plan, appsrc, last)
    }
}

/// Audio dan pembaca tombol Linux.
#[derive(Debug, Default)]
pub(crate) struct LinuxSources;

impl Sources for LinuxSources {
    fn audio(&self, role: Role, input: &AudioInput) -> Result<gst::Element, String> {
        audio_source(role, input)
    }
    fn keys(&self) -> Arc<dyn KeyReader> {
        Arc::new(crate::evdev::Evdev)
    }
}

/// Sumber audio `pipewiresrc` untuk perangkat atau monitor keluaran.
pub(crate) fn audio_source(role: Role, input: &AudioInput) -> Result<gst::Element, String> {
    let (AudioInput::Device(dev) | AudioInput::Monitor(dev)) = input else {
        return Err("sumber audio sintetis dibuat oleh perekam".to_owned());
    };
    let s = gst::ElementFactory::make("pipewiresrc")
        .name(format!("asrc_{}", role.name()))
        .build()
        .map_err(|e| format!("elemen pipewiresrc tidak tersedia: {e}"))?;
    let props = audio_stream_properties(role, input);
    tracing::debug!(%props, "properti stream audio");
    let props: gst::Structure = props
        .parse()
        .map_err(|e| format!("properti stream audio tidak sah: {e}"))?;
    s.set_property("stream-properties", &props);
    if let Some(target) = audio_target(input, dev) {
        s.set_property("target-object", target);
    }
    s.set_property("do-timestamp", true);
    Ok(s)
}

/// Node tujuan: `None` = default sistem. Monitor keluaran dipanggil dengan nama sink (ID inventaris memakai
/// akhiran `.monitor` gaya PulseAudio).
fn audio_target<'a>(input: &AudioInput, dev: &'a str) -> Option<&'a str> {
    if dev == "default" {
        return None;
    }
    Some(match input {
        AudioInput::Monitor(_) => dev.strip_suffix(".monitor").unwrap_or(dev),
        _ => dev,
    })
}

/// Properti stream PipeWire. Perangkat yang dipilih eksplisit **tidak pernah** jatuh ke perangkat lain: tanpa
/// `node.dont-fallback`, target yang tidak ada membuat WirePlumber menyambungkan stream ke sumber default (mis.
/// mikrofon headset, yang juga memaksa profil Bluetooth berpindah dan mengganggu pemutaran); tanpa
/// `node.dont-reconnect`, perangkat yang dicabut membuat stream dipindah ke sumber default secara diam-diam.
/// Dengan keduanya, perangkat hilang = galat jelas dan rekaman disimpan sampai titik itu.
pub(crate) fn audio_stream_properties(role: Role, input: &AudioInput) -> String {
    let explicit =
        matches!(input, AudioInput::Device(d) | AudioInput::Monitor(d) if d != "default");
    let mut p = format!(
        "props,node.name=recco-capture-{},media.name=\"Recco {}\",media.role=Production,node.dont-reconnect=true",
        role.name(),
        role.label()
    );
    if explicit {
        p.push_str(",node.dont-fallback=true");
    }
    if matches!(input, AudioInput::Monitor(_)) {
        // Rekam monitor keluaran (tidak membuat/menyentuh stream pemutaran).
        p.push_str(",stream.capture.sink=true");
    }
    p
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn explicit_audio_devices_never_fall_back_or_follow_default() {
        gst::init().unwrap();
        let mic = AudioInput::Device("alsa_input.usb".into());
        let p = audio_stream_properties(Role::Microphone, &mic);
        assert!(p.contains("node.dont-fallback=true") && p.contains("node.dont-reconnect=true"));
        assert!(!p.contains("capture.sink"));
        assert_eq!(audio_target(&mic, "alsa_input.usb"), Some("alsa_input.usb"));

        let out = AudioInput::Monitor("bluez_output.x.1.monitor".into());
        let p = audio_stream_properties(Role::System, &out);
        assert!(p.contains("stream.capture.sink=true") && p.contains("node.dont-fallback=true"));
        assert_eq!(
            audio_target(&out, "bluez_output.x.1.monitor"),
            Some("bluez_output.x.1")
        );

        // Default: mengikuti default sistem (pilihan pengguna), tetap tidak dipindah diam-diam saat merekam.
        let def = AudioInput::Monitor("default".into());
        let p = audio_stream_properties(Role::System, &def);
        assert!(!p.contains("dont-fallback") && p.contains("node.dont-reconnect=true"));
        assert_eq!(audio_target(&def, "default"), None);
        for input in [mic, out, def] {
            let s = audio_stream_properties(Role::System, &input);
            assert!(s.parse::<gst::Structure>().is_ok(), "{s}");
        }
    }
}
