use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};

use quinn::crypto::rustls::QuicServerConfig;
use tokio::sync::{Notify, mpsc};
use tracing::debug;

use super::config::server_config;
use super::{Endpoint, EndpointOptions, MAX_UNCLAIMED, PeerConnection};
use crate::relay::RelayHook;
use crate::socket::virtual_peer;
use crate::tls::{self, PublicKey};

#[derive(Default)]
pub(super) struct Dispatch {
    waiters: HashMap<PublicKey, mpsc::UnboundedSender<PeerConnection>>,
    unclaimed: VecDeque<PeerConnection>,
}

impl Dispatch {
    fn deliver(&mut self, key: PublicKey, peer: PeerConnection) {
        let unsent = match self.waiters.get(&key) {
            Some(waiter) => waiter.send(peer).err().map(|err| {
                self.waiters.remove(&key);
                err.0
            }),
            None => Some(peer),
        };
        self.unclaimed.extend(unsent);
        while self.unclaimed.len() > MAX_UNCLAIMED {
            if let Some(old) = self.unclaimed.pop_front() {
                old.close("unclaimed");
            }
        }
    }
}

pub(super) async fn accept_loop(
    quinn: quinn::Endpoint,
    crypto: Arc<QuicServerConfig>,
    options: EndpointOptions,
    mtu_upper_bound: Option<u16>,
    hook: Arc<RelayHook>,
    dispatch: Arc<Mutex<Dispatch>>,
    unclaimed: Arc<Notify>,
) {
    while let Some(incoming) = quinn.accept().await {
        let crypto = Arc::clone(&crypto);
        let hook = Arc::clone(&hook);
        let dispatch = Arc::clone(&dispatch);
        let unclaimed = Arc::clone(&unclaimed);
        tokio::spawn(async move {
            let remote = incoming.remote_address();
            let relayed = virtual_peer(remote).is_some();
            let (config, shared) = server_config(&crypto, options, mtu_upper_bound, relayed);
            let connection = match incoming.accept_with(Arc::new(config)) {
                Ok(connecting) => match connecting.await {
                    Ok(connection) => connection,
                    Err(err) => {
                        debug!(%remote, error = %err, "incoming handshake failed");
                        return;
                    }
                },
                Err(err) => {
                    debug!(%remote, error = %err, "incoming connection refused");
                    return;
                }
            };
            let Some(key) = tls::peer_key_of(&connection) else {
                connection.close(quinn::VarInt::from_u32(1), b"identity");
                return;
            };
            let relay = relayed.then(|| hook.relay()).flatten();
            let peer = PeerConnection::new(connection, Some(key), relay, shared);
            let Ok(mut dispatch) = dispatch.lock() else {
                return;
            };
            dispatch.deliver(key, peer);
            unclaimed.notify_waiters();
            unclaimed.notify_one();
        });
    }
}

impl Endpoint {
    pub fn incoming_from(&self, key: PublicKey) -> mpsc::UnboundedReceiver<PeerConnection> {
        let (tx, rx) = mpsc::unbounded_channel();
        if let Ok(mut dispatch) = self.inner.dispatch.lock() {
            let (matching, rest): (Vec<_>, Vec<_>) = dispatch
                .unclaimed
                .drain(..)
                .partition(|conn| conn.peer_key() == Some(key));
            dispatch.unclaimed = rest.into();
            for conn in matching {
                let _ = tx.send(conn);
            }
            dispatch.waiters.insert(key, tx);
        }
        rx
    }

    pub fn forget(&self, key: &PublicKey) {
        if let Ok(mut dispatch) = self.inner.dispatch.lock() {
            dispatch.waiters.remove(key);
        }
    }

    pub async fn accept_peer(&self) -> PeerConnection {
        loop {
            let notified = self.inner.unclaimed.notified();
            if let Some(conn) = self
                .inner
                .dispatch
                .lock()
                .ok()
                .and_then(|mut dispatch| dispatch.unclaimed.pop_front())
            {
                return conn;
            }
            notified.await;
        }
    }
}
