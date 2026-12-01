use std::time::Duration;

use bytes::Bytes;

use coroom_proto::media::{ObjectHeader, Track};

mod clock;
mod frame;
mod limits;
mod pacing;
mod probe;
mod reassembly;
mod receiver;
mod repair;
mod sender;
mod timer;

pub use clock::Clock;
pub use frame::{CompleteFrame, ReceiverStats};
pub use limits::{
    MAX_OPEN_GROUPS, MAX_PENDING_OBJECTS, MAX_TRACK_INTERVAL, MAX_VIDEO_NACK_WAIT,
    MIN_TRACK_INTERVAL,
};
pub use pacing::{
    CAPPED_INTERVALS, CAPPED_KEYFRAME_INTERVALS, DEFAULT_KEYFRAME_PACING_INTERVALS,
    DEFAULT_KEYFRAME_PACING_INTERVALS_MEASURED, FRAME_PACING_SHARE, KEYFRAME_HEADROOM,
    KEYFRAME_PACING_INTERVALS, NACK_BURST, PACING_GAIN, PacingConfig, pacing_duration, pacing_pace,
};
pub use probe::{
    CHECK_PROBE_PACKETS, PROBE_MAX_PACE_KBPS, PROBE_PACE_GAIN, PROBE_PACE_TOLERANCE, PROBE_PACKETS,
    PROBE_POLL, PROBE_SPACING, PROBE_TIMEOUT, PROBE_TRAINS, ProbeOutcome, probe_pace_kbps,
    startup_probe_paces,
};
pub use reassembly::ReceiverCore;
pub use receiver::{MediaReceiver, MediaReceiverConfig};
pub use repair::{
    FEC_FLOOR_MIN_OBJECTS, FEC_FLOOR_RTT_INTERVALS, INITIAL_REPAIR_RATIO, MAX_REPAIR_RATIO,
    repair_ratio_for_loss,
};
pub use sender::{MediaSender, MediaSenderConfig, SendReport};
pub use timer::TimerLag;

pub const LENGTH_PREFIX: usize = 4;

pub const HISTORY_GROUPS: usize = 16;

pub const FEEDBACK_INTERVAL: Duration = Duration::from_millis(50);

pub const PING_INTERVAL: Duration = Duration::from_secs(1);

pub const STALE_QUEUE: Duration = Duration::from_millis(150);

pub const DEFAULT_SOURCE: u64 = 0;

const DEFAULT_FRAME_INTERVAL: Duration = Duration::from_micros(16_667);

pub fn audio_datagram(track: Track, seq: u32, epoch_hint: u16, payload: &[u8]) -> Option<Bytes> {
    let len = u16::try_from(payload.len())
        .ok()
        .filter(|len| usize::from(*len) <= ObjectHeader::MAX_PAYLOAD)?;
    let header = coroom_proto::audio::object_header(track, seq, len, epoch_hint);
    Some(datagram(header, payload))
}

fn datagram(header: ObjectHeader, payload: &[u8]) -> Bytes {
    let mut out = Vec::with_capacity(ObjectHeader::LEN + payload.len());
    out.extend_from_slice(&header.to_bytes());
    out.extend_from_slice(payload);
    Bytes::from(out)
}

fn interval_us(interval: Duration) -> u64 {
    u64::try_from(interval.as_micros())
        .unwrap_or(u64::MAX)
        .max(1)
}

#[cfg(test)]
mod tests;
