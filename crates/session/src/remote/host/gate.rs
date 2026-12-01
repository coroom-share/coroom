use std::time::{Duration, Instant};

use crate::remote::lock;

const STALE_REQUEST_WINDOW: Duration = Duration::from_secs(1);
const KEYFRAME_MARGIN: Duration = Duration::from_millis(10);
pub(super) const MAX_KEYFRAME_SPACING: Duration = Duration::from_secs(1);
const MAX_KEYFRAME_BACKOFF: u32 = 4;
const STORM_SPACINGS: u32 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum KeyframeDecision {
    Now,
    Later(Duration),
    Ignore,
}

#[derive(Debug, Default)]
pub(crate) struct KeyframeGate {
    state: std::sync::Mutex<GateState>,
}

#[derive(Debug, Default)]
struct GateState {
    sent: Option<(u32, Instant)>,
    forced: Option<Instant>,
    backoff: u32,
    deferred: bool,
    storm: bool,
}

impl KeyframeGate {
    pub(crate) fn on_sent(&self, group: u32, at: Instant) {
        lock(&self.state).sent = Some((group, at));
    }

    pub(super) fn on_request(
        &self,
        group: u32,
        rtt: Duration,
        interval: Duration,
        now: Instant,
    ) -> KeyframeDecision {
        let mut state = lock(&self.state);
        if let Some((sent_group, at)) = state.sent
            && (sent_group.wrapping_sub(group) as i32) > 0
            && now.saturating_duration_since(at) < STALE_REQUEST_WINDOW
        {
            return KeyframeDecision::Ignore;
        }
        Self::decide(&mut state, rtt, interval, now)
    }

    pub(super) fn on_resume(
        &self,
        rtt: Duration,
        interval: Duration,
        now: Instant,
    ) -> KeyframeDecision {
        Self::decide(&mut lock(&self.state), rtt, interval, now)
    }

    fn decide(
        state: &mut GateState,
        rtt: Duration,
        interval: Duration,
        now: Instant,
    ) -> KeyframeDecision {
        let pending = state.forced.is_some_and(|forced| {
            state.sent.is_none_or(|(_, at)| at < forced)
                && now.saturating_duration_since(forced) < MAX_KEYFRAME_SPACING
        });
        if pending || state.deferred {
            return KeyframeDecision::Ignore;
        }
        let base = rtt + interval * 2 + KEYFRAME_MARGIN;
        let spacing = (base * (1 << state.backoff)).min(MAX_KEYFRAME_SPACING);
        let since = state.sent.map(|(_, at)| now.saturating_duration_since(at));
        state.storm = since.is_some_and(|since| since < spacing * STORM_SPACINGS);
        match since {
            Some(since) if since < spacing => {
                state.deferred = true;
                KeyframeDecision::Later(spacing - since)
            }
            _ => {
                Self::force(state, now);
                KeyframeDecision::Now
            }
        }
    }

    pub(super) fn fire_deferred(&self, now: Instant) {
        let mut state = lock(&self.state);
        state.deferred = false;
        Self::force(&mut state, now);
    }

    fn force(state: &mut GateState, now: Instant) {
        state.backoff = if state.storm {
            (state.backoff + 1).min(MAX_KEYFRAME_BACKOFF)
        } else {
            0
        };
        state.forced = Some(now);
    }
}
