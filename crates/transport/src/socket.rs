use std::fmt;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};

mod filter;
mod hooked;
mod io;

pub use hooked::HookedSocket;
pub use io::UdpIo;

const VIRTUAL_OCTET: u8 = 240;

const VIRTUAL_PORT: u16 = 1;

pub fn virtual_addr(peer: u32) -> SocketAddr {
    let [_, a, b, c] = peer.to_be_bytes();
    SocketAddr::new(Ipv4Addr::new(VIRTUAL_OCTET, a, b, c).into(), VIRTUAL_PORT)
}

pub fn virtual_peer(addr: SocketAddr) -> Option<u32> {
    match addr.ip().to_canonical() {
        IpAddr::V4(ip) if ip.octets()[0] == VIRTUAL_OCTET && addr.port() == VIRTUAL_PORT => {
            let [_, a, b, c] = ip.octets();
            Some(u32::from_be_bytes([0, a, b, c]))
        }
        _ => None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Segment {
    Quic,
    Consumed,
    Deliver { from: SocketAddr, skip: usize },
}

pub trait SegmentHook: Send + Sync + fmt::Debug + 'static {
    fn inspects(&self, from: SocketAddr) -> bool;

    fn segment(
        &self,
        io: &UdpIo,
        from: SocketAddr,
        to: Option<IpAddr>,
        datagram: &mut [u8],
    ) -> Segment;

    fn flush(&self, _io: &UdpIo) {}

    fn divert(&self, _destination: SocketAddr) -> Divert {
        Divert::Direct
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Divert {
    Direct,
    Relay { relay: SocketAddr, peer: u32 },
    Drop,
}

#[derive(Debug, Default)]
pub struct NoHook;

impl SegmentHook for NoHook {
    fn inspects(&self, _from: SocketAddr) -> bool {
        false
    }

    fn segment(
        &self,
        _io: &UdpIo,
        _from: SocketAddr,
        _to: Option<IpAddr>,
        _datagram: &mut [u8],
    ) -> Segment {
        Segment::Quic
    }
}
