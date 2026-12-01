use std::convert::Infallible;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use http::{HeaderValue, Request, Response, header};
use http_body_util::{BodyExt, Full, Limited};
use hyper::body::Incoming;
use hyper::service::service_fn;
use hyper_util::rt::{TokioExecutor, TokioIo, TokioTimer};
use hyper_util::server::conn::auto;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::TcpListener;
use tokio::sync::watch;
use tokio::task::JoinSet;
use tokio_rustls::TlsAcceptor;
use tracing::debug;

use crate::ServerState;
use crate::routes::{self, dispatch};

const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(10);

pub const HEADER_TIMEOUT: Duration = Duration::from_secs(10);

pub const BODY_TIMEOUT: Duration = Duration::from_secs(20);

const HTTP2_KEEP_ALIVE: Duration = Duration::from_secs(30);

pub const MAX_TCP_CONNECTIONS: usize = 1024;

pub fn alt_svc_value(udp_port: u16) -> String {
    format!("h3=\":{udp_port}\"; ma=86400")
}

type Body = Full<Bytes>;

fn simple(reply: routes::Response) -> Response<Body> {
    let mut response = Response::new(Full::new(Bytes::from(reply.body)));
    *response.status_mut() = reply.status;
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static(reply.content_type),
    );
    response
}

async fn handle(
    state: Arc<ServerState>,
    remote: SocketAddr,
    alt_svc: HeaderValue,
    request: Request<Incoming>,
) -> Result<Response<Body>, Infallible> {
    let (parts, body) = request.into_parts();
    let limit = routes::body_limit(&parts.method, parts.uri.path(), &parts.headers);
    let body = match tokio::time::timeout(BODY_TIMEOUT, Limited::new(body, limit).collect()).await {
        Ok(Ok(collected)) => collected.to_bytes(),
        Err(_) => return Ok(simple(routes::Response::timeout())),
        Ok(Err(_)) => return Ok(simple(routes::Response::too_large())),
    };
    let request = routes::Request::from_parts(&parts, body, remote.ip());
    let mut reply = dispatch(&state, request).await;
    debug!(method = %parts.method, path = parts.uri.path(), status = %reply.status, "TCP");
    let extra = std::mem::take(&mut reply.headers);
    let etag = reply.etag.take();
    let mut response = simple(reply);
    let headers = response.headers_mut();
    for (name, value) in extra {
        headers.insert(name, HeaderValue::from_static(value));
    }
    if let Some(etag) = etag.and_then(|etag| HeaderValue::from_str(&etag).ok()) {
        headers.insert(header::ETAG, etag);
    }
    headers.insert(header::ALT_SVC, alt_svc);
    Ok(response)
}

async fn serve_connection<S>(
    io: S,
    state: Arc<ServerState>,
    remote: SocketAddr,
    alt_svc: HeaderValue,
) where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    let service =
        service_fn(move |request| handle(Arc::clone(&state), remote, alt_svc.clone(), request));
    let mut builder = auto::Builder::new(TokioExecutor::new());
    builder
        .http1()
        .timer(TokioTimer::new())
        .header_read_timeout(HEADER_TIMEOUT);
    builder
        .http2()
        .timer(TokioTimer::new())
        .keep_alive_interval(HTTP2_KEEP_ALIVE)
        .keep_alive_timeout(HTTP2_KEEP_ALIVE);
    if let Err(err) = builder.serve_connection(TokioIo::new(io), service).await {
        debug!(%remote, error = %err, "TCP connection ended");
    }
}

async fn accept_and_serve(
    stream: tokio::net::TcpStream,
    remote: SocketAddr,
    acceptor: Option<TlsAcceptor>,
    state: Arc<ServerState>,
    alt_svc: HeaderValue,
) {
    let _ = stream.set_nodelay(true);
    let Some(acceptor) = acceptor else {
        serve_connection(stream, state, remote, alt_svc).await;
        return;
    };
    match tokio::time::timeout(HANDSHAKE_TIMEOUT, acceptor.accept(stream)).await {
        Ok(Ok(tls)) => serve_connection(tls, state, remote, alt_svc).await,
        Ok(Err(err)) => debug!(%remote, error = %err, "TLS handshake failed"),
        Err(_) => {}
    }
}

pub(crate) async fn serve(
    listener: TcpListener,
    acceptor: Option<TlsAcceptor>,
    udp_port: u16,
    state: Arc<ServerState>,
    mut shutdown: watch::Receiver<bool>,
) -> std::io::Result<()> {
    let alt_svc = HeaderValue::from_str(&alt_svc_value(udp_port))
        .map_err(|err| std::io::Error::other(err.to_string()))?;
    let mut connections = JoinSet::new();
    loop {
        let (stream, remote) = tokio::select! {
            accepted = listener.accept() => match accepted {
                Ok(accepted) => accepted,
                Err(err) => {
                    debug!(error = %err, "TCP accept failed");
                    continue;
                }
            },
            _ = shutdown.changed() => break,
        };
        while connections.try_join_next().is_some() {}
        if connections.len() >= MAX_TCP_CONNECTIONS {
            debug!(%remote, "too many TCP connections; closing the new one");
            drop(stream);
            continue;
        }
        connections.spawn(accept_and_serve(
            stream,
            remote,
            acceptor.clone(),
            Arc::clone(&state),
            alt_svc.clone(),
        ));
    }
    let _ = tokio::time::timeout(Duration::from_secs(2), async {
        while connections.join_next().await.is_some() {}
    })
    .await;
    connections.abort_all();
    Ok(())
}
