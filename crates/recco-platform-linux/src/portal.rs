//! Alur XDG Desktop Portal ScreenCast. Pemilihan sumber dilakukan pengguna lewat dialog portal (persetujuan eksplisit).

use ashpd::desktop::PersistMode;
use ashpd::desktop::Session;
pub(crate) use ashpd::desktop::screencast::SourceType;
use ashpd::desktop::screencast::{
    CursorMode, OpenPipeWireRemoteOptions, Screencast, SelectSourcesOptions, StartCastOptions,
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
        cursor,
        SourceType::MONITOR | SourceType::WINDOW,
    )
    .await
}

/// Seperti `choose`, dengan jenis sumber yang ditawarkan di dialog dibatasi.
pub(crate) async fn choose_sources(
    proxy: &Screencast,
    session: &Session<Screencast>,
    cursor: bool,
    sources: SourceType,
) -> Result<Chosen, CaptureError> {
    let cursor_mode = if cursor {
        CursorMode::EMBEDDED
    } else {
        CursorMode::HIDDEN
    };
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
