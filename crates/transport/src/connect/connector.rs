use std::net::SocketAddr;
use std::time::Duration;

use super::{DirectAttempt, Established, ExtraCandidates, PUNCH_TIMEOUT};
use crate::TransportError;
use crate::quic::{Endpoint, Path};
use crate::tls::PublicKey;

#[derive(Debug, Clone)]
pub struct Connector {
    pub(super) endpoint: Endpoint,
    pub(super) timeout: Duration,
    force_relay: bool,
}

impl Connector {
    pub fn new(endpoint: Endpoint) -> Self {
        Self {
            endpoint,
            timeout: PUNCH_TIMEOUT,
            force_relay: false,
        }
    }

    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    pub fn force_relay(mut self, force: bool) -> Self {
        self.force_relay = force;
        self
    }

    pub async fn connect(
        &self,
        peer: PublicKey,
        candidates: &[SocketAddr],
        relay: Option<SocketAddr>,
    ) -> Result<Established, TransportError> {
        self.connect_with(peer, candidates, relay, None).await
    }

    pub async fn connect_with(
        &self,
        peer: PublicKey,
        candidates: &[SocketAddr],
        relay: Option<SocketAddr>,
        extra: Option<ExtraCandidates>,
    ) -> Result<Established, TransportError> {
        self.endpoint.admit(peer);
        let (candidates, extra) = if self.force_relay {
            (&[][..], None)
        } else {
            (candidates, extra)
        };
        let attempt = self.try_direct_with(peer, candidates, relay, extra).await;
        let Some(connection) = attempt.connection.clone() else {
            return Err(TransportError::Unreachable);
        };
        let path = connection.path();
        let relay_reason = (path == Path::Relayed).then(|| {
            if self.force_relay {
                "relay use was requested".to_owned()
            } else {
                attempt.relay_reason()
            }
        });
        Ok(Established {
            connection,
            path,
            candidates: attempt.candidates,
            relay_reason,
        })
    }

    pub async fn try_direct(
        &self,
        peer: PublicKey,
        candidates: &[SocketAddr],
        relay: Option<SocketAddr>,
    ) -> DirectAttempt {
        self.try_direct_with(peer, candidates, relay, None).await
    }
}
