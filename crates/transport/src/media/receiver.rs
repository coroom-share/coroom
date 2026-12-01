use std::sync::Mutex;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::{Duration, Instant};

use coroom_proto::media::Track;

use super::DEFAULT_FRAME_INTERVAL;
use super::FEEDBACK_INTERVAL;
use super::clock::Clock;
use super::frame::ReceiverStats;
use super::reassembly::ReceiverCore;
use crate::quic::{ControlSender, PeerConnection};

mod io;

const NO_OFFSET: i64 = i64::MIN;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MediaReceiverConfig {
    pub frame_interval: Duration,
}

impl Default for MediaReceiverConfig {
    fn default() -> Self {
        Self {
            frame_interval: DEFAULT_FRAME_INTERVAL,
        }
    }
}

struct ReceiverInner {
    core: ReceiverCore,
    clock: Clock,
    next_feedback: Instant,
    next_ping: Instant,
}

pub struct MediaReceiver {
    conn: PeerConnection,
    control: ControlSender,
    inner: Mutex<ReceiverInner>,
    origin: Instant,
    offset_us: AtomicI64,
    last_pong_us: AtomicI64,
}

impl std::fmt::Debug for MediaReceiver {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MediaReceiver")
            .field("conn", &self.conn)
            .field("stats", &self.stats())
            .finish_non_exhaustive()
    }
}

impl MediaReceiver {
    pub fn new(conn: PeerConnection, control: ControlSender, config: MediaReceiverConfig) -> Self {
        let now = Instant::now();
        let clock = Clock::new();
        Self {
            conn,
            control,
            origin: clock.origin(),
            offset_us: AtomicI64::new(NO_OFFSET),
            last_pong_us: AtomicI64::new(-1),
            inner: Mutex::new(ReceiverInner {
                core: ReceiverCore::new(config.frame_interval),
                clock,
                next_feedback: now + FEEDBACK_INTERVAL,
                next_ping: now,
            }),
        }
    }

    fn atomic_offset(&self) -> Option<i64> {
        let offset = self.offset_us.load(Ordering::Acquire);
        (offset != NO_OFFSET).then_some(offset)
    }

    pub fn last_pong(&self) -> Option<Instant> {
        let us = self.last_pong_us.load(Ordering::Acquire);
        u64::try_from(us)
            .ok()
            .map(|us| self.origin + Duration::from_micros(us))
    }

    pub fn set_track_interval(&self, track: Track, interval: Duration) {
        if let Ok(mut inner) = self.inner.lock() {
            inner.core.set_track_interval(track, interval);
        }
    }

    pub fn resync(&self, track: Track) {
        if let Ok(mut inner) = self.inner.lock() {
            inner.core.resync(track);
        }
    }

    pub fn stats(&self) -> ReceiverStats {
        self.inner
            .lock()
            .map(|inner| inner.core.stats())
            .unwrap_or_default()
    }

    pub fn dropped(&self) -> u64 {
        self.stats().dropped
    }

    pub fn clock_rtt(&self) -> Option<Duration> {
        self.inner.lock().ok().and_then(|inner| inner.clock.rtt())
    }

    pub fn clock_offset_us(&self) -> Option<i64> {
        self.atomic_offset()
    }

    pub fn remote_instant(&self, remote_us: u64) -> Option<Instant> {
        let inner = self.inner.lock().ok()?;
        let offset = inner.clock.offset_us()?;
        let local_us = i64::try_from(remote_us).ok()?.checked_sub(offset)?;
        let origin = inner.clock.origin();
        let magnitude = Duration::from_micros(local_us.unsigned_abs());
        if local_us >= 0 {
            origin.checked_add(magnitude)
        } else {
            origin.checked_sub(magnitude)
        }
    }

    pub fn remote_us(&self, at: Instant) -> Option<u64> {
        let offset = self.atomic_offset()?;
        let local_us = at.saturating_duration_since(self.origin).as_micros() as i64;
        u64::try_from(local_us.checked_add(offset)?).ok()
    }

    pub fn last_probe(&self) -> Option<super::ProbeOutcome> {
        self.inner
            .lock()
            .ok()
            .and_then(|inner| inner.core.last_probe())
    }
}
