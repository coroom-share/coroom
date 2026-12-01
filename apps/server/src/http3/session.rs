use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use h3_webtransport::server::{AcceptedBi, WebTransportSession};
use http::StatusCode;

use crate::ServerState;

use super::reply_status;

type Session = WebTransportSession<h3_quinn::Connection, Bytes>;

const LINGER: Duration = Duration::from_secs(3);

pub(super) async fn serve_signal(session: Session, remote: SocketAddr, state: Arc<ServerState>) {
    let mut signal: Option<tokio::task::JoinHandle<()>> = None;
    let mut signal_done = false;
    loop {
        let accepted = match &mut signal {
            Some(task) => tokio::select! {
                accepted = session.accept_bi() => accepted,
                _ = task => {
                    signal_done = true;
                    break;
                }
            },
            None => session.accept_bi().await,
        };
        match accepted {
            Ok(Some(AcceptedBi::BidiStream(_, stream))) if signal.is_none() => {
                let hub = Arc::clone(&state.hub);
                signal = Some(tokio::spawn(hub.run(stream, remote)));
            }
            Ok(Some(AcceptedBi::BidiStream(..))) => {}
            Ok(Some(AcceptedBi::Request(_, stream))) => {
                tokio::spawn(reply_status(stream, StatusCode::NOT_FOUND));
            }
            Ok(None) | Err(_) => break,
        }
    }
    match signal {
        Some(_) if signal_done => {
            let _ = tokio::time::timeout(LINGER, async {
                while let Ok(Some(_)) = session.accept_bi().await {}
            })
            .await;
        }
        Some(mut task) => {
            if tokio::time::timeout(LINGER, &mut task).await.is_err() {
                task.abort();
            }
        }
        None => {}
    }
}
