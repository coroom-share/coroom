pub mod admin;
pub mod api;
pub mod auth;
pub mod avatar;
pub mod clock;
mod commands;
pub mod config;
pub mod db;
mod error;
#[cfg(feature = "fuzzing")]
pub mod fuzzing;
mod http3;
pub mod probe;
pub mod quota;
pub mod relay;
pub mod routes;
mod server;
pub mod signal;
mod tcp;
pub mod tls;

use std::net::SocketAddr;
use std::sync::Arc;

use auth::AuthState;
use db::Db;
use probe::UdpStatus;
use quota::Quota;
use relay::Relay;
use signal::Hub;
use tls::CertResolver;

pub use commands::{backup, migrate, open_database, reset_password};
pub use config::{Config, TlsMode};
pub use error::ServerError;
pub use server::Server;

pub mod tcp_limits {
    pub use crate::tcp::{BODY_TIMEOUT, HEADER_TIMEOUT, MAX_TCP_CONNECTIONS};
}
pub use tcp::alt_svc_value;
pub use tls::TlsMaterial;

#[derive(Debug)]
pub(crate) struct ServerState {
    pub(crate) config: Config,
    pub(crate) db: Db,
    pub(crate) auth: AuthState,
    pub(crate) hub: Arc<Hub>,
    pub(crate) relay: Arc<Relay>,
    pub(crate) quota: Arc<Quota>,
    pub(crate) certs: Arc<CertResolver>,
    pub(crate) udp: Arc<UdpStatus>,
    pub(crate) udp_addr: SocketAddr,
    pub(crate) tcp_addr: SocketAddr,
}

impl ServerState {
    pub(crate) fn public_udp_port(&self) -> u16 {
        match self.config.public_udp_port {
            0 => self.udp_addr.port(),
            port => port,
        }
    }

    pub(crate) fn public_tcp_port(&self) -> u16 {
        match self.config.public_tcp_port {
            0 => self.tcp_addr.port(),
            port => port,
        }
    }
}
