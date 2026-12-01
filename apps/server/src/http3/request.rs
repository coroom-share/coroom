use std::net::SocketAddr;
use std::sync::Arc;

use bytes::{Buf, Bytes};
use h3::server::RequestStream;
use http::{Request, Response, StatusCode, header};
use tracing::{debug, warn};

use crate::ServerState;
use crate::routes::{self, dispatch};

pub(super) async fn reply_status<S>(mut stream: RequestStream<S, Bytes>, status: StatusCode)
where
    S: h3::quic::BidiStream<Bytes>,
{
    if let Ok(response) = Response::builder().status(status).body(()) {
        let _ = stream.send_response(response).await;
        let _ = stream.finish().await;
    }
}

async fn read_body<S>(stream: &mut RequestStream<S, Bytes>, limit: usize) -> Option<Option<Bytes>>
where
    S: h3::quic::BidiStream<Bytes>,
{
    let mut body = Vec::new();
    let mut too_large = false;
    loop {
        match stream.recv_data().await {
            Ok(Some(mut chunk)) => {
                while chunk.has_remaining() {
                    let part = chunk.chunk();
                    let len = part.len();
                    if body.len() + len > limit {
                        too_large = true;
                    } else {
                        body.extend_from_slice(part);
                    }
                    chunk.advance(len);
                }
            }
            Ok(None) => return Some((!too_large).then(|| Bytes::from(body))),
            Err(err) => {
                debug!(error = %err, "invalid HTTP/3 body");
                return None;
            }
        }
    }
}

pub(super) async fn handle_request<S>(
    request: Request<()>,
    mut stream: RequestStream<S, Bytes>,
    remote: SocketAddr,
    state: Arc<ServerState>,
) where
    S: h3::quic::BidiStream<Bytes>,
{
    let limit = routes::body_limit(request.method(), request.uri().path(), request.headers());
    let Some(body) = read_body(&mut stream, limit).await else {
        return;
    };
    let reply = match body {
        None => routes::Response::too_large(),
        Some(body) => {
            let (parts, ()) = request.into_parts();
            let request = routes::Request::from_parts(&parts, body, remote.ip());
            debug!(method = %request.method, path = %request.path, "HTTP/3");
            dispatch(&state, request).await
        }
    };

    let mut builder = Response::builder()
        .status(reply.status)
        .header(header::CONTENT_TYPE, reply.content_type);
    for (name, value) in &reply.headers {
        builder = builder.header(*name, *value);
    }
    if let Some(etag) = &reply.etag {
        builder = builder.header(header::ETAG, etag.as_str());
    }
    let response = match builder.body(()) {
        Ok(response) => response,
        Err(err) => {
            warn!(error = %err, "invalid HTTP/3 response");
            return;
        }
    };

    let result = async {
        stream.send_response(response).await?;
        stream.send_data(Bytes::from(reply.body)).await?;
        stream.finish().await
    }
    .await;
    if let Err(err) = result {
        debug!(error = %err, "could not send the HTTP/3 response");
    }
}
