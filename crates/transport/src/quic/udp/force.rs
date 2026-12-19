//! Socket buffers above the system cap where the process may: on Linux with `CAP_NET_ADMIN`,
//! `SO_RCVBUFFORCE`/`SO_SNDBUFFORCE` ignore `net.core.rmem_max`/`wmem_max`. The server image gives
//! its binary `CAP_NET_ADMIN` as a permitted file capability (granted only when the container
//! adds it, as the Compose file does); it is made effective just for these two calls on this
//! thread. Elsewhere, or without the capability, an error and the caller asks the usual way.

use std::io;

#[cfg(target_os = "linux")]
pub(super) fn grow(socket: &socket2::Socket, size: usize) -> io::Result<()> {
    use rustix::net::sockopt::{
        set_socket_recv_buffer_size_force, set_socket_send_buffer_size_force,
    };
    use rustix::thread::{CapabilitySet, capabilities, set_capabilities};

    let sets = capabilities(None)?;
    if !sets.permitted.contains(CapabilitySet::NET_ADMIN) {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    let raised = !sets.effective.contains(CapabilitySet::NET_ADMIN);
    if raised {
        let mut effective = sets;
        effective.effective |= CapabilitySet::NET_ADMIN;
        set_capabilities(None, effective)?;
    }
    let forced = set_socket_recv_buffer_size_force(socket, size)
        .and_then(|()| set_socket_send_buffer_size_force(socket, size));
    if raised && let Err(err) = set_capabilities(None, sets) {
        tracing::warn!(error = %err, "could not drop CAP_NET_ADMIN after growing the UDP buffers");
    }
    Ok(forced?)
}

#[cfg(not(target_os = "linux"))]
pub(super) fn grow(_socket: &socket2::Socket, _size: usize) -> io::Result<()> {
    Err(io::ErrorKind::Unsupported.into())
}
