use std::os::fd::OwnedFd;

use ashpd::desktop::screencast::{CursorMode, Screencast, SelectSourcesOptions};
use ashpd::desktop::{PersistMode, Session};

use super::portal::{Sources, picked_target, portal_error, runtime, shared_area, sources};
use super::restore::PortalFailure;
use super::{DIALOG_TIMEOUT, PORTAL_TIMEOUT, backend};
use crate::{CaptureError, PickedShare, ShareKind, SharedArea};

pub(super) struct ScreenCastOpen {
    pub(super) node_id: u32,
    pub(super) restore_token: Option<String>,
    pub(super) fd: OwnedFd,
    pub(super) session: Session<Screencast>,
    pub(super) area: SharedArea,
    size: Option<(i32, i32)>,
}

struct Started {
    node_id: u32,
    restore_token: Option<String>,
    area: SharedArea,
    size: Option<(i32, i32)>,
}

pub(super) async fn cursor_mode(proxy: &Screencast) -> CursorMode {
    tokio::time::timeout(PORTAL_TIMEOUT, proxy.available_cursor_modes())
        .await
        .ok()
        .and_then(Result::ok)
        .filter(|modes| modes.contains(CursorMode::Metadata))
        .map_or(CursorMode::Hidden, |_| CursorMode::Metadata)
}

async fn open_screencast(
    proxy: &Screencast,
    session: &Session<Screencast>,
    cursor_mode: CursorMode,
    restore_token: Option<&str>,
    sources: Sources,
) -> Result<Started, CaptureError> {
    let mut options = SelectSourcesOptions::default()
        .set_cursor_mode(cursor_mode)
        .set_sources(sources)
        .set_multiple(false);
    if proxy.version() >= 4 {
        options = options
            .set_persist_mode(PersistMode::ExplicitlyRevoked)
            .set_restore_token(restore_token);
    }
    proxy
        .select_sources(session, options)
        .await
        .map_err(portal_error)?
        .response()
        .map_err(portal_error)?;
    let streams = proxy
        .start(session, None, Default::default())
        .await
        .map_err(portal_error)?
        .response()
        .map_err(portal_error)?;
    let Some(stream) = streams.streams().first() else {
        return Err(CaptureError::PermissionDenied);
    };
    Ok(Started {
        node_id: stream.pipe_wire_node_id(),
        restore_token: streams.restore_token().map(str::to_owned),
        area: shared_area(
            stream.source_type(),
            stream.position(),
            stream.size(),
            stream.mapping_id(),
        ),
        size: stream.size(),
    })
}

async fn closing<T>(
    session: &Session<Screencast>,
    failure: PortalFailure,
) -> Result<T, PortalFailure> {
    let _ = tokio::time::timeout(PORTAL_TIMEOUT, session.close()).await;
    Err(failure)
}

pub(super) async fn screencast_with_timeout(
    proxy: &Screencast,
    cursor_mode: CursorMode,
    restore_token: Option<&str>,
    sources: Sources,
) -> Result<ScreenCastOpen, PortalFailure> {
    tracing::debug!("ScreenCast portal: opening session and dialog");
    let session = proxy
        .create_session(Default::default())
        .await
        .map_err(|err| PortalFailure::Portal(portal_error(err)))?;
    let started = tokio::time::timeout(
        DIALOG_TIMEOUT,
        open_screencast(proxy, &session, cursor_mode, restore_token, sources),
    )
    .await;
    let started = match started {
        Ok(Ok(started)) => started,
        Ok(Err(CaptureError::PermissionDenied)) => {
            return closing(
                &session,
                PortalFailure::Dialog(CaptureError::PermissionDenied),
            )
            .await;
        }
        Ok(Err(other)) => return closing(&session, PortalFailure::Portal(other)).await,
        Err(_) => {
            let secs = DIALOG_TIMEOUT.as_secs();
            tracing::warn!(
                "the ScreenCast portal dialog was not answered in {secs} s; closing the session"
            );
            let failure = PortalFailure::Dialog(backend(format!(
                "the ScreenCast portal dialog did not finish in {secs} s (was it shown?)"
            )));
            return closing(&session, failure).await;
        }
    };
    let fd = match tokio::time::timeout(
        PORTAL_TIMEOUT,
        proxy.open_pipe_wire_remote(&session, Default::default()),
    )
    .await
    {
        Ok(Ok(fd)) => fd,
        Ok(Err(err)) => return closing(&session, PortalFailure::Portal(portal_error(err))).await,
        Err(_) => {
            let failure = PortalFailure::Portal(backend(format!(
                "the portal did not open the PipeWire socket in {} s",
                PORTAL_TIMEOUT.as_secs()
            )));
            return closing(&session, failure).await;
        }
    };
    Ok(ScreenCastOpen {
        node_id: started.node_id,
        restore_token: started.restore_token,
        fd,
        session,
        area: started.area,
        size: started.size,
    })
}

pub(super) fn portal_timeout() -> CaptureError {
    backend(format!(
        "the ScreenCast portal did not answer in {} s",
        PORTAL_TIMEOUT.as_secs()
    ))
}

pub fn pick(kind: ShareKind) -> Result<PickedShare, CaptureError> {
    runtime()?.block_on(async {
        let proxy = tokio::time::timeout(PORTAL_TIMEOUT, Screencast::new())
            .await
            .map_err(|_| portal_timeout())?
            .map_err(portal_error)?;
        if proxy.version() < 4 {
            return Err(CaptureError::Unsupported(
                "this desktop's ScreenCast portal does not remember the choice (version 4 or \
                 later needed): you choose when the stream starts"
                    .into(),
            ));
        }
        let cursor_mode = cursor_mode(&proxy).await;
        let screen = screencast_with_timeout(&proxy, cursor_mode, None, sources(kind))
            .await
            .map_err(PortalFailure::into_error)?;
        let _ = screen.session.close().await;
        Ok(PickedShare {
            target: picked_target(&screen.area, screen.size),
            restore_token: screen.restore_token,
        })
    })
}
