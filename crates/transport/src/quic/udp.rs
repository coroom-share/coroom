use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr};

use tracing::debug;

use super::{SMALL_SOCKET_BUFFER, SOCKET_BUFFER};
use crate::TransportError;
use crate::relay::{RelayHook, SendRaw};
use crate::socket::HookedSocket;

mod force;

/// Asks for `SOCKET_BUFFER` both ways: forced past the system cap where the process may
/// (`CAP_NET_ADMIN` on Linux, which the server's Compose file grants), else the usual request,
/// which Linux caps at `net.core.rmem_max`/`wmem_max`.
pub fn grow_socket_buffers(socket: &socket2::Socket) {
    let forced = force::grow(socket, SOCKET_BUFFER).is_ok();
    if !forced {
        if let Err(err) = socket.set_recv_buffer_size(SOCKET_BUFFER) {
            tracing::warn!(error = %err, "could not grow the UDP socket receive buffer");
        }
        if let Err(err) = socket.set_send_buffer_size(SOCKET_BUFFER) {
            tracing::warn!(error = %err, "could not grow the UDP socket send buffer");
        }
    }
    let recv = socket.recv_buffer_size().unwrap_or(0);
    let send = socket.send_buffer_size().unwrap_or(0);
    tracing::info!(recv, send, forced, "UDP socket buffers");
    if recv < SMALL_SOCKET_BUFFER {
        tracing::warn!(
            recv,
            "the system granted a small UDP receive buffer: a large keyframe may be lost whole \
             (on Linux: sysctl -w net.core.rmem_max=8388608 net.core.wmem_max=8388608, or \
             CAP_NET_ADMIN for the process)"
        );
    }
}

pub fn bind_udp_socket(addr: SocketAddr) -> std::io::Result<std::net::UdpSocket> {
    use socket2::{Domain, Protocol, Socket, Type};

    let socket = Socket::new(Domain::for_address(addr), Type::DGRAM, Some(Protocol::UDP))?;
    if addr.is_ipv6() && addr.ip().is_unspecified() {
        socket.set_only_v6(false)?;
    }
    grow_socket_buffers(&socket);
    socket.bind(&addr.into())?;
    Ok(socket.into())
}

pub(super) fn bind_socket(addr: Option<SocketAddr>) -> Result<std::net::UdpSocket, TransportError> {
    if let Some(addr) = addr {
        return Ok(bind_udp_socket(addr)?);
    }
    bind_udp_socket(SocketAddr::from((Ipv6Addr::UNSPECIFIED, 0))).or_else(|err| {
        debug!(error = %err, "no IPv6 dual stack; the endpoint uses IPv4 only");
        Ok(bind_udp_socket(SocketAddr::from((
            Ipv4Addr::UNSPECIFIED,
            0,
        )))?)
    })
}

impl SendRaw for HookedSocket<RelayHook> {
    fn send_raw(&self, to: SocketAddr, frame: &[u8]) {
        if let Err(err) = self.io().send(to, None, frame, None) {
            debug!(%to, error = %err, "relay frame not sent");
        }
    }
}
