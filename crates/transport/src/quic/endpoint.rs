use std::fmt;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};

use quinn::crypto::rustls::QuicServerConfig;
use tokio::sync::Notify;
use tokio::task::JoinHandle;

use super::EndpointOptions;
use super::accept::{Dispatch, accept_loop};
use super::config::{endpoint_config, local_mtu_upper_bound, server_config};
use super::timers::high_resolution_timers;
use super::udp::bind_socket;
use crate::TransportError;
use crate::relay::RelayHook;
use crate::socket::HookedSocket;
use crate::tls::{self, Admitted, IdentityKey, PublicKey};
use coroom_crypto::Identity;

pub(super) struct EndpointInner {
    pub(super) quinn: quinn::Endpoint,
    pub(super) socket: Arc<HookedSocket<RelayHook>>,
    pub(super) hook: Arc<RelayHook>,
    pub(super) key: IdentityKey,
    admitted: Admitted,
    pub(super) options: EndpointOptions,
    pub(super) mtu_upper_bound: Option<u16>,
    pub(super) dispatch: Arc<Mutex<Dispatch>>,
    pub(super) unclaimed: Arc<Notify>,
    accept_task: JoinHandle<()>,
}

impl Drop for EndpointInner {
    fn drop(&mut self) {
        self.accept_task.abort();
    }
}

#[derive(Clone)]
pub struct Endpoint {
    pub(super) inner: Arc<EndpointInner>,
}

impl fmt::Debug for Endpoint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Endpoint")
            .field("local_addr", &self.local_addr().ok())
            .field("identity", &self.inner.key)
            .finish_non_exhaustive()
    }
}

impl Endpoint {
    pub fn bind(
        identity: &Identity,
        addr: Option<SocketAddr>,
        options: EndpointOptions,
    ) -> Result<Self, TransportError> {
        high_resolution_timers();
        let key = IdentityKey::new(identity)?;
        let admitted = Admitted::default();
        let crypto = Arc::new(
            QuicServerConfig::try_from(tls::peer_server_config(&key, admitted.clone())?)
                .map_err(|err| TransportError::Tls(err.to_string()))?,
        );
        let runtime = quinn::default_runtime().ok_or_else(|| {
            TransportError::Protocol("the Endpoint needs a tokio runtime".to_owned())
        })?;
        let hook = Arc::new(RelayHook::default());
        let socket = HookedSocket::new(bind_socket(addr)?, Arc::clone(&hook))?;
        let mtu_upper_bound = local_mtu_upper_bound();
        let (config, _) = server_config(&crypto, options, mtu_upper_bound, false);
        let quinn = quinn::Endpoint::new_with_abstract_socket(
            endpoint_config(),
            Some(config),
            Arc::clone(&socket) as Arc<dyn quinn::AsyncUdpSocket>,
            runtime,
        )?;
        let dispatch = Arc::new(Mutex::new(Dispatch::default()));
        let unclaimed = Arc::new(Notify::new());
        let accept_task = tokio::spawn(accept_loop(
            quinn.clone(),
            crypto,
            options,
            mtu_upper_bound,
            Arc::clone(&hook),
            Arc::clone(&dispatch),
            Arc::clone(&unclaimed),
        ));
        Ok(Self {
            inner: Arc::new(EndpointInner {
                quinn,
                socket,
                hook,
                key,
                admitted,
                options,
                mtu_upper_bound,
                dispatch,
                unclaimed,
                accept_task,
            }),
        })
    }

    pub fn local_addr(&self) -> Result<SocketAddr, TransportError> {
        Ok(self.inner.quinn.local_addr()?)
    }

    pub fn public_key(&self) -> PublicKey {
        self.inner.key.public_key()
    }

    pub fn options(&self) -> EndpointOptions {
        self.inner.options
    }

    pub fn quinn(&self) -> &quinn::Endpoint {
        &self.inner.quinn
    }

    pub fn admit(&self, key: PublicKey) {
        self.inner.admitted.insert(key);
    }

    pub fn revoke(&self, key: &PublicKey) {
        self.inner.admitted.remove(key);
    }

    pub fn close(&self) {
        self.inner.quinn.close(quinn::VarInt::from_u32(0), b"close");
    }

    pub(super) fn map_addr(&self, addr: SocketAddr) -> SocketAddr {
        match (addr, self.inner.quinn.local_addr()) {
            (SocketAddr::V4(v4), Ok(SocketAddr::V6(_))) => {
                SocketAddr::new(v4.ip().to_ipv6_mapped().into(), v4.port())
            }
            _ => addr,
        }
    }
}
