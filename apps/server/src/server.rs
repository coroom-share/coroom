mod run;
#[cfg(test)]
mod tests;

use std::net::{Ipv4Addr, SocketAddr};
use std::sync::Arc;

use quinn::crypto::rustls::QuicServerConfig;
use tokio::net::TcpListener;
use tracing::warn;

use coroom_transport::rate::{Congestion, CongestionShared};

use crate::auth::AuthState;
use crate::probe::UdpStatus;
use crate::quota::Quota;
use crate::relay::Relay;
use crate::signal::{Hub, HubConfig};
use crate::tls::{self, CertResolver, TlsMaterial};
use crate::{Config, ServerError, ServerState, open_database};

const SIGNALING_TARGET_KBPS: u32 = 1_000;

fn ipv4_fallback(addr: SocketAddr) -> Option<SocketAddr> {
    match addr {
        SocketAddr::V6(v6) if v6.ip().is_unspecified() => {
            Some(SocketAddr::from((Ipv4Addr::UNSPECIFIED, v6.port())))
        }
        _ => None,
    }
}

async fn bind_tcp(addr: SocketAddr) -> Result<TcpListener, ServerError> {
    let what = "open the TCP socket";
    match TcpListener::bind(addr).await {
        Ok(listener) => Ok(listener),
        Err(err) => match ipv4_fallback(addr) {
            Some(v4) => {
                let listener = TcpListener::bind(v4)
                    .await
                    .map_err(|_| ServerError::io(what, addr, err))?;
                warn!(tcp = %v4, "IPv6 unavailable; TCP listens on IPv4 only");
                Ok(listener)
            }
            None => Err(ServerError::io(what, addr, err)),
        },
    }
}

fn bind_udp(
    addr: SocketAddr,
    server_config: quinn::ServerConfig,
    relay: &Arc<Relay>,
) -> Result<quinn::Endpoint, ServerError> {
    let runtime = quinn::default_runtime()
        .ok_or_else(|| ServerError::Config("the server needs a tokio runtime".into()))?;
    let open = |addr: SocketAddr, server_config: quinn::ServerConfig| {
        let socket = coroom_transport::socket::HookedSocket::new(
            coroom_transport::quic::bind_udp_socket(addr)?,
            Arc::clone(relay),
        )?;
        quinn::Endpoint::new_with_abstract_socket(
            coroom_transport::quic::endpoint_config(),
            Some(server_config),
            socket,
            Arc::clone(&runtime),
        )
    };
    let what = "open the UDP socket";
    match open(addr, server_config.clone()) {
        Ok(endpoint) => Ok(endpoint),
        Err(err) => match ipv4_fallback(addr) {
            Some(v4) => {
                let endpoint =
                    open(v4, server_config).map_err(|_| ServerError::io(what, addr, err))?;
                warn!(udp = %v4, "IPv6 unavailable; HTTP/3 listens on IPv4 only");
                Ok(endpoint)
            }
            None => Err(ServerError::io(what, addr, err)),
        },
    }
}

pub struct Server {
    endpoint: quinn::Endpoint,
    listener: TcpListener,
    acceptor: Option<tokio_rustls::TlsAcceptor>,
    udp_addr: SocketAddr,
    tcp_addr: SocketAddr,
    state: Arc<ServerState>,
    quota_cuts: tokio::sync::mpsc::UnboundedReceiver<u64>,
}

impl Server {
    pub async fn bind(config: &Config) -> Result<Self, ServerError> {
        let quota_gb = config.relay_quota_gb_per_month;
        if !(quota_gb >= 0.0 && quota_gb.is_finite()) {
            return Err(ServerError::Config(
                "COROOM_RELAY_QUOTA_GB_PER_MONTH must be 0 or a positive number".to_owned(),
            ));
        }
        let db = open_database(config).await?;
        let certs = Arc::new(CertResolver::new(&TlsMaterial::load(config)?)?);
        let quic_config = QuicServerConfig::try_from(tls::quic_server_config(Arc::clone(&certs))?)
            .map_err(|err| ServerError::Tls(err.to_string()))?;
        let mut server_config = quinn::ServerConfig::with_crypto(Arc::new(quic_config));
        server_config.transport_config(Arc::new(coroom_transport::quic::transport_config(
            &CongestionShared::new(SIGNALING_TARGET_KBPS),
            Congestion::Standard,
        )));
        let quota = Arc::new(Quota::new(db.clone(), config.quota_bytes()));
        let relay = if config.relay_enabled {
            Relay::with_limits(Some(Arc::clone(&quota)), config.relay_max_kbps)
        } else {
            Relay::disabled(Some(Arc::clone(&quota)))
        };
        let endpoint = bind_udp(config.bind_udp, server_config, &relay)?;
        let udp_addr = endpoint
            .local_addr()
            .map_err(|err| ServerError::io("read the UDP address", config.bind_udp, err))?;

        let listener = bind_tcp(config.bind_tcp).await?;
        let tcp_addr = listener
            .local_addr()
            .map_err(|err| ServerError::io("read the TCP address", config.bind_tcp, err))?;
        let acceptor = if config.tcp_plain {
            warn!("COROOM_TCP_PLAIN=true: TCP without TLS, for development only");
            None
        } else {
            let tcp_config = tls::tcp_server_config(Arc::clone(&certs))?;
            Some(tokio_rustls::TlsAcceptor::from(Arc::new(tcp_config)))
        };

        if config.dev_token.is_some() {
            warn!(
                "development mode: COROOM_DEV_TOKEN is set and signaling accepts that token \
                 without an account; do not use it on a public server"
            );
        }
        let (cuts_tx, quota_cuts) = tokio::sync::mpsc::unbounded_channel();
        relay.set_exceeded_sender(cuts_tx);
        let hub_config = HubConfig {
            dev_token: config.dev_token.clone(),
            max_guests: config.max_guests_per_room,
            relay_enabled: config.relay_enabled,
        };
        let hub = Hub::with_accounts(
            hub_config,
            Arc::clone(&relay),
            db.clone(),
            Arc::clone(&quota),
        );
        let state = Arc::new(ServerState {
            config: config.clone(),
            db,
            auth: AuthState::default(),
            hub,
            relay,
            quota,
            certs,
            udp: Arc::new(UdpStatus::default()),
            udp_addr,
            tcp_addr,
        });
        Ok(Self {
            endpoint,
            listener,
            acceptor,
            udp_addr,
            tcp_addr,
            state,
            quota_cuts,
        })
    }

    pub fn udp_addr(&self) -> SocketAddr {
        self.udp_addr
    }

    pub fn tcp_addr(&self) -> SocketAddr {
        self.tcp_addr
    }

    pub fn fingerprint(&self) -> String {
        self.state.certs.fingerprint()
    }

    pub fn certificates(&self) -> Arc<CertResolver> {
        Arc::clone(&self.state.certs)
    }
}
