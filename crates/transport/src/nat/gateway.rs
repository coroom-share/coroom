use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, UdpSocket};
use std::sync::{PoisonError, RwLock};

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
use linux as platform;
#[cfg(windows)]
mod win32;
#[cfg(windows)]
use win32 as platform;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DefaultRoute {
    pub gateway: Ipv4Addr,
    pub mtu: Option<u32>,
}

static INJECTED: RwLock<Option<DefaultRoute>> = RwLock::new(None);

pub fn set_default_route(route: Option<DefaultRoute>) {
    *INJECTED.write().unwrap_or_else(PoisonError::into_inner) = route;
}

pub fn default_route() -> Result<DefaultRoute, String> {
    let injected = INJECTED
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    match injected {
        Some(route) => Ok(route),
        None => platform::default_route(),
    }
}

pub fn default_gateway() -> Result<Ipv4Addr, String> {
    default_route().map(|route| route.gateway)
}

pub(super) fn local_ip_towards(gateway: Ipv4Addr) -> Result<Ipv4Addr, String> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).map_err(|err| err.to_string())?;
    socket
        .connect(SocketAddrV4::new(gateway, super::GATEWAY_PORT))
        .map_err(|err| err.to_string())?;
    match socket.local_addr().map_err(|err| err.to_string())? {
        SocketAddr::V4(addr) if !addr.ip().is_unspecified() => Ok(*addr.ip()),
        other => Err(format!(
            "the system gives no IPv4 address towards {gateway} ({other})"
        )),
    }
}

#[cfg(not(any(target_os = "linux", windows)))]
mod platform {
    use super::DefaultRoute;

    pub fn default_route() -> Result<DefaultRoute, String> {
        Err(
            "the routing table cannot be read on this system and the application has not set the route yet"
                .to_owned(),
        )
    }
}
