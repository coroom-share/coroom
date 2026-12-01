use std::time::Duration;

use coroom_proto::media::Track;

pub const MAX_VIDEO_NACK_WAIT: Duration = Duration::from_millis(400);

pub const MIN_TRACK_INTERVAL: Duration = Duration::from_micros(4_167);

pub const MAX_TRACK_INTERVAL: Duration = Duration::from_micros(66_667);

pub const MAX_OPEN_GROUPS: usize = 64;

pub const MAX_PENDING_OBJECTS: usize = 1 << 17;

pub(super) const DEADLINE_INTERVALS: f64 = 1.5;

pub(super) const MAX_DEADLINE_INTERVALS: f64 = 4.0;

pub(super) const MAX_NACKS: u8 = 2;

pub(super) const RESET_DISTANCE: u32 = 1024;

pub(super) const MAX_PLACEHOLDERS: u32 = 8;

pub(super) const RECENT_GROUPS: usize = 8;

pub(super) const MAX_OWD_SAMPLES: usize = 64;

pub(super) fn nack_wait(track: Track, interval: Duration, rtt: Duration) -> Duration {
    let base = interval.mul_f64(MAX_DEADLINE_INTERVALS);
    if track == Track::Video {
        base.max((rtt * 3 + interval).min(MAX_VIDEO_NACK_WAIT))
    } else {
        base
    }
}

pub(super) fn keyframe_hold(interval: Duration, rtt: Duration) -> Duration {
    (rtt * 2 + interval * 4).max(Duration::from_millis(50))
}
