use std::fmt;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::mpsc;
use tokio::task::JoinHandle;

use super::datagrams::{TrackQueues, route_datagrams};
use super::streams::{StreamRoutes, route_streams};
use super::{BiStream, Path, canonical};
use crate::TransportError;
use crate::rate::CongestionShared;
use crate::socket::virtual_peer;
use crate::tls::PublicKey;

pub(super) struct PeerInner {
    pub(super) conn: quinn::Connection,
    peer_key: Option<PublicKey>,
    relay: Option<SocketAddr>,
    congestion: Arc<CongestionShared>,
    pub(super) control: tokio::sync::Mutex<mpsc::Receiver<BiStream>>,
    pub(super) input: tokio::sync::Mutex<mpsc::Receiver<BiStream>>,
    pub(super) blob: tokio::sync::Mutex<mpsc::Receiver<BiStream>>,
    pub(super) queues: Arc<TrackQueues>,
    pub(super) send_queue_capacity: usize,
    streams_task: JoinHandle<()>,
    datagrams_task: JoinHandle<()>,
}

impl Drop for PeerInner {
    fn drop(&mut self) {
        self.streams_task.abort();
        self.datagrams_task.abort();
    }
}

#[derive(Clone)]
pub struct PeerConnection {
    pub(super) inner: Arc<PeerInner>,
}

impl fmt::Debug for PeerConnection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PeerConnection")
            .field("remote", &self.remote_address())
            .field("path", &self.path())
            .finish_non_exhaustive()
    }
}

impl PeerConnection {
    pub(crate) fn new(
        conn: quinn::Connection,
        peer_key: Option<PublicKey>,
        relay: Option<SocketAddr>,
        congestion: Arc<CongestionShared>,
    ) -> Self {
        let (control_tx, control_rx) = mpsc::channel(8);
        let (input_tx, input_rx) = mpsc::channel(8);
        let (blob_tx, blob_rx) = mpsc::channel(8);
        let routes = StreamRoutes {
            control: control_tx,
            input: input_tx,
            blob: blob_tx,
        };
        let streams_task = tokio::spawn(route_streams(conn.clone(), routes));
        let queues = Arc::new(TrackQueues::default());
        let datagrams_task = tokio::spawn(route_datagrams(conn.clone(), Arc::clone(&queues)));
        Self {
            inner: Arc::new(PeerInner {
                send_queue_capacity: conn.datagram_send_buffer_space(),
                conn,
                peer_key,
                relay,
                congestion,
                control: tokio::sync::Mutex::new(control_rx),
                input: tokio::sync::Mutex::new(input_rx),
                blob: tokio::sync::Mutex::new(blob_rx),
                queues,
                streams_task,
                datagrams_task,
            }),
        }
    }

    pub fn quinn(&self) -> &quinn::Connection {
        &self.inner.conn
    }

    pub fn peer_key(&self) -> Option<PublicKey> {
        self.inner.peer_key
    }

    pub fn path(&self) -> Path {
        if self.inner.relay.is_some() || virtual_peer(self.inner.conn.remote_address()).is_some() {
            Path::Relayed
        } else {
            Path::Direct
        }
    }

    pub fn remote_address(&self) -> SocketAddr {
        self.inner
            .relay
            .unwrap_or_else(|| canonical(self.inner.conn.remote_address()))
    }

    pub fn rtt(&self) -> Duration {
        self.inner.conn.rtt()
    }

    pub fn stats(&self) -> quinn::ConnectionStats {
        self.inner.conn.stats()
    }

    pub fn congestion(&self) -> &Arc<CongestionShared> {
        &self.inner.congestion
    }

    pub fn set_target_kbps(&self, kbps: u32) {
        self.inner.congestion.set_target_kbps(kbps);
    }

    pub async fn closed(&self) -> TransportError {
        TransportError::Connection(self.inner.conn.closed().await)
    }

    pub fn close(&self, reason: &str) {
        self.inner
            .conn
            .close(quinn::VarInt::from_u32(0), reason.as_bytes());
    }

    pub(super) fn closed_error(&self) -> TransportError {
        match self.inner.conn.close_reason() {
            Some(reason) => TransportError::Connection(reason),
            None => TransportError::Closed,
        }
    }
}
