mod request;
mod session;

use std::sync::Arc;
use std::time::Duration;

use h3::ext::Protocol;
use h3_webtransport::server::WebTransportSession;
use http::{Method, StatusCode};
use tokio::sync::watch;
use tracing::{debug, info};

use coroom_transport::proto::Alpn;
use coroom_transport::quic::canonical;

use crate::ServerState;
use crate::signal::SIGNAL_PATH;

use request::{handle_request, reply_status};
use session::serve_signal;

pub(crate) async fn serve(
    endpoint: quinn::Endpoint,
    state: Arc<ServerState>,
    mut shutdown: watch::Receiver<bool>,
) {
    loop {
        tokio::select! {
            incoming = endpoint.accept() => {
                let Some(incoming) = incoming else { break };
                tokio::spawn(handle_incoming(incoming, Arc::clone(&state)));
            }
            _ = shutdown.changed() => break,
        }
    }
    info!("closing the QUIC endpoint");
    endpoint.close(quinn::VarInt::from_u32(0), b"shutdown");
    let _ = tokio::time::timeout(Duration::from_secs(2), endpoint.wait_idle()).await;
}

async fn handle_incoming(incoming: quinn::Incoming, state: Arc<ServerState>) {
    let remote = incoming.remote_address();
    let mut connecting = match incoming.accept() {
        Ok(connecting) => connecting,
        Err(err) => {
            debug!(%remote, error = %err, "QUIC connection refused");
            return;
        }
    };
    let alpn = connecting
        .handshake_data()
        .await
        .ok()
        .and_then(|data| data.downcast::<quinn::crypto::rustls::HandshakeData>().ok())
        .and_then(|data| data.protocol)
        .and_then(|protocol| Alpn::from_bytes(&protocol));
    let connection = match connecting.await {
        Ok(connection) => connection,
        Err(err) => {
            debug!(%remote, error = %err, "QUIC handshake failed");
            return;
        }
    };
    debug!(%remote, ?alpn, "QUIC connection accepted");
    match alpn {
        Some(Alpn::Http3) => serve_h3(connection, state).await,
        _ => connection.close(quinn::VarInt::from_u32(0x0178), b"unsupported ALPN"),
    }
}

async fn serve_h3(connection: quinn::Connection, state: Arc<ServerState>) {
    let remote = canonical(connection.remote_address());
    let mut h3_conn = match h3::server::builder()
        .enable_webtransport(true)
        .enable_extended_connect(true)
        .enable_datagram(true)
        .max_webtransport_sessions(1)
        .send_grease(true)
        .build(h3_quinn::Connection::new(connection))
        .await
    {
        Ok(conn) => conn,
        Err(err) => {
            debug!(%remote, error = %err, "could not start HTTP/3");
            return;
        }
    };

    loop {
        match h3_conn.accept().await {
            Ok(Some(resolver)) => {
                let (request, stream) = match resolver.resolve_request().await {
                    Ok(parts) => parts,
                    Err(err) => {
                        debug!(error = %err, "invalid HTTP/3 request");
                        continue;
                    }
                };
                let webtransport = request.method() == Method::CONNECT
                    && request.extensions().get::<Protocol>() == Some(&Protocol::WEB_TRANSPORT);
                if !webtransport {
                    tokio::spawn(handle_request(request, stream, remote, Arc::clone(&state)));
                    continue;
                }
                if request.uri().path() != SIGNAL_PATH {
                    tokio::spawn(reply_status(stream, StatusCode::NOT_FOUND));
                    continue;
                }
                match WebTransportSession::accept(request, stream, h3_conn).await {
                    Ok(session) => serve_signal(session, remote, state).await,
                    Err(err) => debug!(%remote, error = %err, "WebTransport session failed"),
                }
                return;
            }
            Ok(None) => break,
            Err(err) if err.is_h3_no_error() => break,
            Err(err) => {
                debug!(%remote, error = %err, "HTTP/3 connection ended");
                break;
            }
        }
    }
}
