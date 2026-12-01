use std::time::Instant;

use crate::media::PROBE_MAX_PACE_KBPS;

use super::{
    BURST_HOLD, BURST_TARGET_SHARE, LOSS_GROW, PROBE_MAX_INTERVAL, PROBE_START_SHARE, PROBE_STEP,
    QUEUE_THRESHOLD, RAISE_ROOM, RAMP_INTERVAL, RAMP_MIN_GAIN, RAMP_STEP, RateController,
    TRAIN_FAILS,
};

impl RateController {
    pub fn probe_due(&mut self, now: Instant) -> Option<u32> {
        let since = |at: Option<Instant>| at.map(|at| now.saturating_duration_since(at));
        if self.probe_pending.is_some() {
            return None;
        }
        let Some(cap) = self.burst_cap else {
            return self.reprobe_due(now);
        };
        if since(self.probe_at).is_some_and(|elapsed| elapsed < self.probe_interval) {
            return None;
        }
        let quiet = self.last_cut.is_none()
            && self.raised.is_none()
            && self.loss <= self.inherent_loss + LOSS_GROW / 2.0
            && since(self.burst_cut_at).is_none_or(|elapsed| elapsed >= BURST_HOLD * 2);
        if !quiet {
            return None;
        }
        let limited = self.estimate.min(self.loss_estimate) >= 0.9 * cap * BURST_TARGET_SHARE;
        let step = cap * PROBE_STEP;
        let raise = cap * (1.0 + (PROBE_STEP - 1.0) / 2.0);
        if limited && self.train_fails >= TRAIN_FAILS {
            self.train_fails = 0;
            self.probe_at = Some(now);
            if self
                .train_room
                .is_some_and(|room| room >= raise * RAISE_ROOM)
            {
                self.raised = Some((cap, now));
                self.burst_cap = Some(raise);
            } else {
                self.probe_interval = (self.probe_interval * 2).min(PROBE_MAX_INTERVAL);
            }
            return None;
        }
        let pace = if limited {
            step.round() as u32
        } else if self.natural_pace > cap {
            step.max(self.natural_pace).round() as u32
        } else {
            return None;
        };
        self.probe_pending = Some(pace.clamp(1, PROBE_MAX_PACE_KBPS));
        self.probe_at = Some(now);
        self.train_at = Some(now);
        self.probe_pending
    }

    fn reprobe_due(&mut self, now: Instant) -> Option<u32> {
        let (probed, _) = self.probed?;
        let (pace, interval) = match self.distrusted {
            Some(before) => (before.max(probed * PROBE_STEP), self.probe_interval),
            None if self.ramp && f64::from(PROBE_MAX_PACE_KBPS) >= probed * RAMP_MIN_GAIN => {
                (probed * RAMP_STEP, RAMP_INTERVAL)
            }
            None => return None,
        };
        if self
            .probe_at
            .is_some_and(|at| now.saturating_duration_since(at) < interval)
        {
            return None;
        }
        let threshold = QUEUE_THRESHOLD.as_secs_f64() * 1000.0;
        let quiet = self.hold_until.is_none_or(|until| now >= until)
            && self.queue_ms < threshold / 2.0
            && self.loss <= self.inherent_loss + LOSS_GROW / 2.0;
        let limited = self.estimate.min(self.loss_estimate) >= 0.9 * probed * PROBE_START_SHARE
            && probed * PROBE_START_SHARE < f64::from(self.config.max_kbps);
        if !quiet || !limited {
            return None;
        }
        let pace = (pace.max(1.0).round() as u32).min(PROBE_MAX_PACE_KBPS);
        self.probe_pending = Some(pace);
        self.probe_at = Some(now);
        self.train_at = Some(now);
        self.probe_pending
    }

    pub(super) fn distrust_probe(&mut self, at: f64) {
        if let Some((kbps, when)) = self.probed {
            if at < kbps {
                self.distrusted = Some(self.distrusted.map_or(kbps, |before| before.max(kbps)));
            }
            self.probed = Some((kbps.min(at), when));
        }
    }
}
