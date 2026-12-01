use std::net::{IpAddr, SocketAddr};
use std::sync::{Mutex, RwLock};

use tokio::sync::mpsc;

use coroom_proto::relay::{DATA_HEADER, Frame, is_relay_frame};

use crate::quic::canonical;
use crate::socket::{Divert, Segment, SegmentHook, UdpIo, virtual_addr, virtual_peer};

#[derive(Debug, Clone, Copy)]
pub(super) struct Route {
    pub(super) relay: SocketAddr,
    pub(super) bound: bool,
}

#[derive(Debug, Default)]
pub struct RelayHook {
    route: RwLock<Option<Route>>,
    frames: Mutex<Option<mpsc::UnboundedSender<Vec<u8>>>>,
}

impl RelayHook {
    fn route(&self) -> Option<Route> {
        self.route.read().ok().and_then(|route| *route)
    }

    pub(super) fn set_route(&self, route: Option<Route>) {
        if let Ok(mut current) = self.route.write() {
            *current = route;
        }
    }

    pub(super) fn set_frames(&self, frames: Option<mpsc::UnboundedSender<Vec<u8>>>) {
        if let Ok(mut current) = self.frames.lock() {
            *current = frames;
        }
    }

    pub fn relay(&self) -> Option<SocketAddr> {
        self.route()
            .filter(|route| route.bound)
            .map(|route| route.relay)
    }
}

impl SegmentHook for RelayHook {
    fn inspects(&self, from: SocketAddr) -> bool {
        self.route()
            .is_some_and(|route| route.relay == canonical(from))
    }

    fn segment(
        &self,
        io: &UdpIo,
        _from: SocketAddr,
        _to: Option<IpAddr>,
        datagram: &mut [u8],
    ) -> Segment {
        if !is_relay_frame(datagram) {
            return Segment::Quic;
        }
        match Frame::parse(datagram) {
            Some(Frame::Data { peer, packet }) if !packet.is_empty() => Segment::Deliver {
                from: io.map(virtual_addr(peer)),
                skip: DATA_HEADER,
            },
            Some(Frame::Data { .. }) | None => Segment::Consumed,
            Some(_) => {
                if let Ok(frames) = self.frames.lock()
                    && let Some(frames) = frames.as_ref()
                {
                    let _ = frames.send(datagram.to_vec());
                }
                Segment::Consumed
            }
        }
    }

    fn divert(&self, destination: SocketAddr) -> Divert {
        let Some(peer) = virtual_peer(destination) else {
            return Divert::Direct;
        };
        match self.route() {
            Some(Route { relay, bound: true }) => Divert::Relay { relay, peer },
            _ => Divert::Drop,
        }
    }
}
