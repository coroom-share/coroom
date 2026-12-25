use std::fmt;
use std::net::SocketAddr;
use std::time::Duration;

use crate::rate::Congestion;

mod accept;
mod blob;
mod config;
mod control;
mod datagrams;
mod dial;
mod endpoint;
mod peer;
mod reads;
mod streams;
mod timers;
mod udp;

pub use blob::{
    BLOB_PRIORITY, BLOB_READ_CHUNK, read_blob, read_blob_frame, write_blob_frame, write_paced,
};
pub use config::{datagram_send_buffer, endpoint_config, mtu_upper_bound, transport_config};
pub(crate) use control::spawn_writer;
pub use control::{ControlReceiver, ControlSender, ControlStream};
pub use endpoint::Endpoint;
pub use peer::PeerConnection;
pub use udp::{bind_udp_socket, grow_socket_buffers};

pub const KEEP_ALIVE: Duration = Duration::from_millis(2_500);
pub const MAX_ACK_DELAY: Duration = Duration::from_millis(5);
pub const IDLE_TIMEOUT: Duration = Duration::from_secs(8);
pub const INITIAL_MTU: u16 = 1252;
pub const DEFAULT_MTU_UPPER_BOUND: u16 = 1452;
const MTU_HEADERS: u32 = 48;
pub const HELLO_TIMEOUT: Duration = Duration::from_secs(5);
const DATAGRAM_BUFFER: usize = 4 * 1024 * 1024;
pub const SEND_QUEUE_TIME: Duration = Duration::from_millis(250);
const MIN_SEND_BUFFER: usize = 512 * 1024;
pub const SOCKET_BUFFER: usize = 8 * 1024 * 1024;
const SMALL_SOCKET_BUFFER: usize = 1024 * 1024;
pub const DATAGRAM_QUEUE: usize = 4096;
const MAX_UNCLAIMED: usize = 16;
const CONTROL_QUEUE: usize = 1024;
pub(crate) const STREAM_CONTROL: u8 = 0x01;
pub(crate) const STREAM_INPUT: u8 = 0x02;
pub(crate) const STREAM_BLOB: u8 = 0x03;

pub type BiStream = (quinn::SendStream, quinn::RecvStream);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Path {
    Direct,
    Relayed,
}

impl fmt::Display for Path {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Path::Direct => "direct",
            Path::Relayed => "relay",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EndpointOptions {
    pub congestion: Congestion,
    pub initial_target_kbps: u32,
}

impl EndpointOptions {
    pub fn max_kbps(&self) -> u32 {
        self.initial_target_kbps
    }
}

impl Default for EndpointOptions {
    fn default() -> Self {
        Self {
            congestion: Congestion::Media,
            initial_target_kbps: crate::rate::RateConfig::default().start_kbps,
        }
    }
}

pub fn canonical(addr: SocketAddr) -> SocketAddr {
    SocketAddr::new(addr.ip().to_canonical(), addr.port())
}

#[cfg(test)]
mod tests;
