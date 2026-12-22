//! Alur XDG Desktop Portal ScreenCast. Pemilihan sumber dilakukan pengguna lewat dialog portal (persetujuan eksplisit).

use ashpd::desktop::PersistMode;
use ashpd::desktop::Session;
pub(crate) use ashpd::desktop::screencast::CursorMode;
pub(crate) use ashpd::desktop::screencast::SourceType;
use ashpd::desktop::screencast::{
    OpenPipeWireRemoteOptions, Screencast, SelectSourcesOptions, StartCastOptions,
};
use recco_platform::CaptureError;
use std::os::fd::OwnedFd;

/// Sumber yang dipilih pengguna.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Chosen {
    pub node_id: u32,
    pub size: Option<(i32, i32)>,
}

pub(crate) fn map_error(e: ashpd::Error) -> CaptureError {
    use ashpd::desktop::ResponseError;
    match e {
        ashpd::Error::Response(ResponseError::Cancelled)
        | ashpd::Error::Portal(ashpd::PortalError::Cancelled(_)) => CaptureError::Cancelled,
        other => CaptureError::Portal(other.to_string()),
    }
}

/// Apakah portal ScreenCast dapat mengirim posisi kursor (`cursor_mode` Metadata, bit 4 `AvailableCursorModes`).
/// Hanya membaca properti portal: tidak membuka dialog dan tidak menangkap apa pun.
pub(crate) async fn cursor_metadata_supported() -> Result<(), String> {
    let proxy = Screencast::new().await.map_err(|e| {
        tracing::info!(error = %e, "portal ScreenCast tidak tersedia");
        "Sistem tidak menyediakan layanan berbagi layar, jadi posisi tetikus tidak dapat dibaca."
            .to_owned()
    })?;
    let modes = proxy.available_cursor_modes().await.map_err(|e| {
        tracing::info!(error = %e, "AvailableCursorModes tidak terbaca");
        "Sistem tidak memberi tahu cara membagikan posisi tetikus.".to_owned()
    })?;
    tracing::info!(?modes, "mode kursor portal");
    if modes.contains(CursorMode::METADATA) {
        Ok(())
    } else {
        Err("Layanan berbagi layar di sistem ini tidak mengirim posisi tetikus, jadi area tidak dapat \
             mengikutinya. Gunakan Wilayah atau Layar."
            .to_owned())
    }
}

/// Sambung ke portal dan buat sesi.
pub(crate) async fn create_session() -> Result<(Screencast, Session<Screencast>), CaptureError> {
    crate::host_app::ensure_registered();
    let proxy = Screencast::new().await.map_err(map_error)?;
    let session = proxy
        .create_session(Default::default())
        .await
        .map_err(map_error)?;
    Ok((proxy, session))
}

/// Tampilkan dialog pemilihan dan tunggu keputusan pengguna. Tidak ada token persisten: persetujuan diminta setiap kali.
pub(crate) async fn choose(
    proxy: &Screencast,
    session: &Session<Screencast>,
    cursor: bool,
) -> Result<Chosen, CaptureError> {
    choose_sources(
        proxy,
        session,
        cursor_mode(cursor),
        SourceType::MONITOR | SourceType::WINDOW,
    )
    .await
}

/// Kursor digambar ke frame atau disembunyikan (mode biasa).
pub(crate) fn cursor_mode(cursor: bool) -> CursorMode {
    if cursor {
        CursorMode::EMBEDDED
    } else {
        CursorMode::HIDDEN
    }
}

/// Seperti `choose`, dengan jenis sumber yang ditawarkan di dialog dibatasi.
pub(crate) async fn choose_sources(
    proxy: &Screencast,
    session: &Session<Screencast>,
    cursor_mode: CursorMode,
    sources: SourceType,
) -> Result<Chosen, CaptureError> {
    let opts = SelectSourcesOptions::default()
        .set_sources(sources)
        .set_cursor_mode(cursor_mode)
        .set_multiple(false)
        .set_persist_mode(PersistMode::DoNot);
    proxy
        .select_sources(session, opts)
        .await
        .map_err(map_error)?
        .response()
        .map_err(map_error)?;
    let streams = proxy
        .start(session, None, StartCastOptions::default())
        .await
        .map_err(map_error)?
        .response()
        .map_err(map_error)?;
    let first = streams.streams().first().ok_or(CaptureError::NoStream)?;
    Ok(Chosen {
        node_id: first.pipe_wire_node_id(),
        size: first.size(),
    })
}

/// Buka koneksi PipeWire khusus untuk sesi ini.
pub(crate) async fn open_remote(
    proxy: &Screencast,
    session: &Session<Screencast>,
) -> Result<OwnedFd, CaptureError> {
    proxy
        .open_pipe_wire_remote(session, OpenPipeWireRemoteOptions::default())
        .await
        .map_err(map_error)
}
