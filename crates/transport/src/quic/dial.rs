use std::net::SocketAddr;
use std::sync::Arc;

use quinn::crypto::rustls::QuicClientConfig;

use super::config::{endpoint_transport_config, path_mtu_upper_bound};
use super::{Endpoint, PeerConnection};
use crate::TransportError;
use crate::rate::{Congestion, CongestionShared};
use crate::relay::{self, RelayBinding, RelayParams, SendRaw};
use crate::socket::virtual_peer;
use crate::tls::{self, PublicKey, ServerTrust};
use coroom_proto::Alpn;

impl Endpoint {
    pub async fn connect_peer(
        &self,
        addr: SocketAddr,
        expected: PublicKey,
    ) -> Result<PeerConnection, TransportError> {
        let crypto =
            QuicClientConfig::try_from(tls::peer_client_config(&self.inner.key, expected)?)
                .map_err(|err| TransportError::Tls(err.to_string()))?;
        let shared = CongestionShared::new(self.inner.options.initial_target_kbps);
        let relayed = virtual_peer(addr).is_some();
        let mut config = quinn::ClientConfig::new(Arc::new(crypto));
        config.transport_config(Arc::new(endpoint_transport_config(
            &shared,
            self.inner.options.congestion,
            self.inner.options.max_kbps(),
            path_mtu_upper_bound(self.inner.mtu_upper_bound, relayed),
        )));
        let connection = self
            .inner
            .quinn
            .connect_with(config, self.map_addr(addr), tls::PEER_SERVER_NAME)?
            .await?;
        let key = tls::peer_key_of(&connection)
            .ok_or_else(|| TransportError::Tls("the peer presented no raw key".to_owned()))?;
        if key != expected {
            connection.close(quinn::VarInt::from_u32(1), b"identity");
            return Err(TransportError::Tls("unexpected peer identity".to_owned()));
        }
        let relay = relayed.then(|| self.inner.hook.relay()).flatten();
        Ok(PeerConnection::new(connection, Some(key), relay, shared))
    }

    pub async fn bind_relay(&self, params: RelayParams) -> Result<RelayBinding, TransportError> {
        relay::bind(
            Arc::clone(&self.inner.socket) as Arc<dyn SendRaw>,
            Arc::clone(&self.inner.hook),
            params,
        )
        .await
    }

    pub async fn connect_server(
        &self,
        addr: SocketAddr,
        server_name: &str,
        trust: &ServerTrust,
        alpn: Alpn,
    ) -> Result<(quinn::Connection, Arc<CongestionShared>), TransportError> {
        let crypto = QuicClientConfig::try_from(tls::server_client_config(trust, alpn)?)
            .map_err(|err| TransportError::Tls(err.to_string()))?;
        let shared = CongestionShared::new(self.inner.options.initial_target_kbps);
        let congestion = match alpn {
            Alpn::Http3 => Congestion::Standard,
            Alpn::P2p => self.inner.options.congestion,
        };
        let mut config = quinn::ClientConfig::new(Arc::new(crypto));
        config.transport_config(Arc::new(endpoint_transport_config(
            &shared,
            congestion,
            self.inner.options.max_kbps(),
            self.inner.mtu_upper_bound,
        )));
        let connection = self
            .inner
            .quinn
            .connect_with(config, self.map_addr(addr), server_name)?
            .await?;
        Ok((connection, shared))
    }
}
