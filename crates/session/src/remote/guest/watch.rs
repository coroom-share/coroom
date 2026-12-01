use std::time::{Duration, Instant};

use super::super::MEDIA_WATCHDOG;
use crate::latency::{LatencyLedger, Stage};

pub(super) const WATCH_PERIOD: Duration = Duration::from_millis(100);

const STALL: Duration = Duration::from_millis(500);

const FIRST_FRAME_GRACE: Duration = Duration::from_secs(1);

const RESUME_SCAN: u64 = 256;

#[derive(Debug)]
pub(super) struct MediaWatchdog {
    datagrams: u64,
    last_sign: Instant,
}

impl MediaWatchdog {
    pub(super) fn new(now: Instant, datagrams: u64) -> Self {
        Self {
            datagrams,
            last_sign: now,
        }
    }

    pub(super) fn dead(
        &mut self,
        now: Instant,
        datagrams: u64,
        last_pong: Option<Instant>,
        codec_known: bool,
    ) -> Option<Duration> {
        if datagrams != self.datagrams {
            self.datagrams = datagrams;
            self.last_sign = now;
        }
        if let Some(pong) = last_pong
            && pong > self.last_sign
        {
            self.last_sign = pong;
        }
        let silence = now.saturating_duration_since(self.last_sign);
        (codec_known && silence >= MEDIA_WATCHDOG).then_some(silence)
    }
}

pub(super) struct VideoWatch {
    decoded: u64,
    decoded_at: Option<Instant>,
    pub(super) received_at: Option<Instant>,
    started: Instant,
}

impl VideoWatch {
    pub(super) fn new(decoded: u64) -> Self {
        Self {
            decoded,
            decoded_at: None,
            received_at: None,
            started: Instant::now(),
        }
    }

    pub(super) fn stalled(&mut self, now: Instant, decoded: u64, codec_known: bool) -> bool {
        if decoded != self.decoded {
            self.decoded = decoded;
            self.decoded_at = Some(now);
        }
        if !codec_known {
            return false;
        }
        match self.decoded_at {
            None => {
                self.received_at.is_some()
                    || now.saturating_duration_since(self.started) >= FIRST_FRAME_GRACE
            }
            Some(at) => {
                self.received_at.is_some_and(|received| received > at)
                    && now.saturating_duration_since(at) >= STALL
            }
        }
    }
}

pub(super) struct Resumed {
    at: Instant,
    pub(super) first: Option<u64>,
    pub(super) last: Option<u64>,
}

impl Resumed {
    pub(super) fn new(at: Instant) -> Self {
        Self {
            at,
            first: None,
            last: None,
        }
    }

    pub(super) fn decoded(&self, ledger: &LatencyLedger) -> bool {
        let (Some(first), Some(last)) = (self.first, self.last) else {
            return false;
        };
        let decoded = (first..=last.min(first.saturating_add(RESUME_SCAN)))
            .filter_map(|id| ledger.timeline(id)?.at(Stage::Decoded))
            .min();
        let Some(decoded) = decoded else {
            return false;
        };
        let ms = decoded.saturating_duration_since(self.at).as_secs_f64() * 1000.0;
        tracing::info!(
            ms = format_args!("{ms:.1}"),
            "first frame decoded after turning the video on"
        );
        true
    }
}
