use std::os::fd::OwnedFd;
use std::thread::{self, JoinHandle};

use ashpd::desktop::Session;
use ashpd::desktop::screencast::Screencast;
use tokio::sync::oneshot;

use super::input::{EisSender, InputSession, connect_input};
use super::portal::{Sources, portal_error, runtime};
use super::restore::open_restoring;
use super::screencast::{cursor_mode, portal_timeout, screencast_with_timeout};
use super::{PORTAL_TIMEOUT, backend};
use crate::CaptureError;

pub(super) struct PortalStream {
    pub(super) fd: OwnedFd,
    pub(super) node_id: u32,
    pub(super) restore_token: Option<String>,
    pub(super) input_token: Option<String>,
    pub(super) token_rejected: bool,
}

pub(super) struct PortalFailed {
    pub(super) error: CaptureError,
    pub(super) token_rejected: bool,
}

struct Held {
    _proxy: Screencast,
    session: Session<Screencast>,
    input: Option<InputSession>,
}

type Ready = std::sync::mpsc::Sender<Result<PortalStream, PortalFailed>>;

pub(super) type PortalHandles = (PortalStream, oneshot::Sender<()>, JoinHandle<()>);

fn failed(error: CaptureError) -> PortalFailed {
    PortalFailed {
        error,
        token_rejected: false,
    }
}

async fn open(
    restore_token: Option<String>,
    input_token: Option<String>,
    eis: Option<&EisSender>,
    sources: Sources,
) -> Result<(PortalStream, Held), PortalFailed> {
    tracing::debug!("ScreenCast portal: connecting");
    let proxy = tokio::time::timeout(PORTAL_TIMEOUT, Screencast::new())
        .await
        .map_err(|_| failed(portal_timeout()))?
        .map_err(|err| failed(portal_error(err)))?;
    tracing::debug!(version = proxy.version(), "ScreenCast portal connected");
    let cursor_mode = cursor_mode(&proxy).await;
    let (screen, token_rejected) = open_restoring(restore_token, |token| {
        let proxy = &proxy;
        async move { screencast_with_timeout(proxy, cursor_mode, token.as_deref(), sources).await }
    })
    .await;
    let screen = screen.map_err(|failure| PortalFailed {
        error: failure.into_error(),
        token_rejected,
    })?;
    tracing::debug!(node_id = screen.node_id, area = ?screen.area, "portal: capture open");
    let (input, input_token) = match eis {
        Some(eis) => connect_input(eis, input_token.as_deref(), screen.area).await,
        None => (None, None),
    };
    Ok((
        PortalStream {
            fd: screen.fd,
            node_id: screen.node_id,
            restore_token: screen.restore_token,
            input_token,
            token_rejected,
        },
        Held {
            _proxy: proxy,
            session: screen.session,
            input,
        },
    ))
}

async fn serve(
    tokens: (Option<String>, Option<String>),
    eis: Option<EisSender>,
    sources: Sources,
    ready: Ready,
    stop: oneshot::Receiver<()>,
) {
    match open(tokens.0, tokens.1, eis.as_ref(), sources).await {
        Ok((stream, held)) => {
            if ready.send(Ok(stream)).is_ok() {
                let _ = stop.await;
            }
            if let Some(input) = held.input {
                let _ = input.session.close().await;
            }
            let _ = held.session.close().await;
        }
        Err(err) => {
            if let Some(eis) = &eis {
                let _ = eis.send(Err(format!("the capture did not open: {}", err.error)));
            }
            let _ = ready.send(Err(err));
        }
    }
}

pub(super) fn spawn_portal(
    restore_token: Option<String>,
    input_token: Option<String>,
    eis: Option<EisSender>,
    sources: Sources,
) -> Result<PortalHandles, PortalFailed> {
    let (ready_tx, ready_rx) = std::sync::mpsc::channel();
    let (stop_tx, stop_rx) = oneshot::channel();
    let handle = thread::Builder::new()
        .name("portal".into())
        .spawn(move || match runtime() {
            Ok(rt) => rt.block_on(serve(
                (restore_token, input_token),
                eis,
                sources,
                ready_tx,
                stop_rx,
            )),
            Err(err) => {
                let _ = ready_tx.send(Err(failed(err)));
            }
        })
        .map_err(|err| {
            failed(backend(format!(
                "could not create the portal thread: {err}"
            )))
        })?;
    match ready_rx.recv() {
        Ok(Ok(stream)) => Ok((stream, stop_tx, handle)),
        Ok(Err(err)) => {
            let _ = handle.join();
            Err(err)
        }
        Err(_) => {
            let _ = handle.join();
            Err(failed(backend("the portal thread ended without answering")))
        }
    }
}
