use std::io;
use std::net::{IpAddr, SocketAddr};

use quinn::udp::{Transmit, UdpSocketState};
use tokio::io::Interest;

#[derive(Debug)]
pub struct UdpIo {
    pub(super) io: tokio::net::UdpSocket,
    pub(super) state: UdpSocketState,
    dual_stack: bool,
}

impl UdpIo {
    pub(super) fn new(socket: std::net::UdpSocket) -> io::Result<Self> {
        socket.set_nonblocking(true)?;
        let state = UdpSocketState::new((&socket).into())?;
        let dual_stack = socket.local_addr()?.is_ipv6();
        Ok(Self {
            io: tokio::net::UdpSocket::from_std(socket)?,
            state,
            dual_stack,
        })
    }

    pub fn map(&self, addr: SocketAddr) -> SocketAddr {
        match addr {
            SocketAddr::V4(v4) if self.dual_stack => {
                SocketAddr::new(v4.ip().to_ipv6_mapped().into(), v4.port())
            }
            _ => addr,
        }
    }

    pub fn send(
        &self,
        destination: SocketAddr,
        from: Option<IpAddr>,
        contents: &[u8],
        segment_size: Option<usize>,
    ) -> io::Result<()> {
        self.send_transmit(&Transmit {
            destination: self.map(destination),
            ecn: None,
            contents,
            segment_size: segment_size.filter(|size| *size < contents.len()),
            src_ip: from,
        })
    }

    pub(super) fn send_transmit(&self, transmit: &Transmit<'_>) -> io::Result<()> {
        self.io.try_io(Interest::WRITABLE, || {
            self.state.send((&self.io).into(), transmit)
        })
    }

    pub fn max_gso_segments(&self) -> usize {
        self.state.max_gso_segments()
    }
}
