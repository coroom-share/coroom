use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;

use bytes::Bytes;
use http::Method;

use crate::auth::AuthState;
use crate::config::Config;
use crate::probe::UdpStatus;
use crate::quota::Quota;
use crate::relay::Relay;
use crate::routes::Request;
use crate::signal::{Hub, HubConfig};
use crate::tls::{CertResolver, TlsMaterial};
use crate::{ServerError, ServerState, open_database};

pub(super) async fn build(
    config: Config,
    any: SocketAddr,
) -> Result<Arc<ServerState>, ServerError> {
    let db = open_database(&config).await?;
    let material = TlsMaterial::load(&config)?;
    let certs = Arc::new(CertResolver::new(&material)?);
    let quota = Arc::new(Quota::new(db.clone(), config.quota_bytes()));
    let relay = Relay::with_limits(Some(Arc::clone(&quota)), config.relay_max_kbps);
    let hub = Hub::with_accounts(
        HubConfig {
            dev_token: config.dev_token.clone(),
            max_guests: config.max_guests_per_room,
            relay_enabled: true,
        },
        Arc::clone(&relay),
        db.clone(),
        Arc::clone(&quota),
    );
    Ok(Arc::new(ServerState {
        config,
        db,
        auth: AuthState::default(),
        hub,
        relay,
        quota,
        certs,
        udp: Arc::new(UdpStatus::default()),
        udp_addr: any,
        tcp_addr: any,
    }))
}

pub(super) fn request(method: Method, path: &str, auth: Option<&str>, body: &[u8]) -> Request {
    let (path, query) = match path.split_once('?') {
        Some((path, query)) => (path, Some(query.to_owned())),
        None => (path, None),
    };
    Request {
        method,
        path: path.to_owned(),
        query,
        authorization: auth.map(|token| format!("Bearer {token}")),
        if_none_match: None,
        body: Bytes::copy_from_slice(body),
        remote: IpAddr::from(Ipv4Addr::LOCALHOST),
    }
}
