use std::cmp::Ordering;

use coroom_transport::TransportError;
use coroom_transport::proto::PROTOCOL_VERSION;
use coroom_transport::proto::signal::ErrorCode;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProtocolGap {
    ClientOlder { server: u16, client: u16 },
    ServerOlder { server: u16, client: u16 },
}

pub fn protocol_gap(server: u16) -> Option<ProtocolGap> {
    protocol_gap_with(server, PROTOCOL_VERSION)
}

pub fn protocol_gap_with(server: u16, client: u16) -> Option<ProtocolGap> {
    match server.cmp(&client) {
        _ if server == 0 => None,
        Ordering::Equal => None,
        Ordering::Greater => Some(ProtocolGap::ClientOlder { server, client }),
        Ordering::Less => Some(ProtocolGap::ServerOlder { server, client }),
    }
}

pub fn is_protocol_rejection(err: &TransportError) -> bool {
    matches!(
        err,
        TransportError::Rejected {
            code: ErrorCode::ProtocolVersion,
            ..
        }
    )
}
