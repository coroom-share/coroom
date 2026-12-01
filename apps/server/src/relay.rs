mod binding;
mod bucket;
mod forward;
mod hook;
mod server;
mod state;
#[cfg(test)]
mod tests;

use std::time::Duration;

use coroom_transport::proto::control::Role;
use coroom_transport::proto::signal::PeerId;

pub use server::Relay;

pub type Token = [u8; 32];

const COOKIE_EPOCH: Duration = Duration::from_secs(30);

const SWEEP_INTERVAL: Duration = Duration::from_secs(10);

const BUCKET_HEADROOM: f64 = 1.05;
const BUCKET_EXTRA_KBPS: f64 = 512.0;

const MAX_BATCH_BYTES: usize = 64_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Grant {
    pub room: u64,
    pub peer: PeerId,
    pub role: Role,
    pub identity_pk: [u8; 32],
    pub host_user: Option<i64>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RoomCounters {
    pub bytes: u64,
    pub dropped: u64,
}
