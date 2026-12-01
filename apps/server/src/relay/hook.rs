use std::net::{IpAddr, SocketAddr};

use coroom_transport::proto::PROTOCOL_VERSION;
use coroom_transport::proto::relay::{ErrorCode, Frame, is_relay_frame, kind};
use coroom_transport::quic::canonical;
use coroom_transport::socket::{Segment, SegmentHook, UdpIo};

use super::Relay;

impl SegmentHook for Relay {
    fn inspects(&self, _from: SocketAddr) -> bool {
        self.enabled
    }

    fn segment(
        &self,
        io: &UdpIo,
        from: SocketAddr,
        to: Option<IpAddr>,
        datagram: &mut [u8],
    ) -> Segment {
        if !is_relay_frame(datagram) {
            return Segment::Quic;
        }
        let from = canonical(from);
        if datagram.first() == Some(&kind::DATA) {
            if !self.forward(io, from, datagram) {
                Self::reply(io, from, to, Frame::Error(ErrorCode::NotBound));
            }
            return Segment::Consumed;
        }
        match Frame::parse(datagram) {
            Some(Frame::Allocate { version, token_id }) => {
                self.allocate(io, from, to, version, token_id);
            }
            Some(Frame::Bind {
                version,
                token_id,
                cookie,
                mac,
            }) => {
                if version == PROTOCOL_VERSION {
                    self.bind(io, from, to, token_id, cookie, mac);
                } else {
                    Self::reply(io, from, to, Frame::Error(ErrorCode::Version));
                }
            }
            Some(Frame::Refresh) => self.refresh(io, from, to),
            _ => {}
        }
        Segment::Consumed
    }

    fn flush(&self, io: &UdpIo) {
        if let Ok(mut inner) = self.inner.lock() {
            Self::send_batch(io, &mut inner.batch);
        }
        self.charge_pending();
    }
}
