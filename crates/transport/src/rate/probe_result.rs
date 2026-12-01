use std::time::Instant;

use super::{
    BURST_TARGET_SHARE, PROBE_INTERVAL, PROBE_MAX_INTERVAL, RAMP_MIN_GAIN, RateController,
};

impl RateController {
    pub fn on_probe(&mut self, now: Instant, pace: u32, kbps: Option<u32>, lost: u16, sent: u16) {
        let pace_f = f64::from(pace.max(1));
        let delivered = kbps.map(f64::from);
        let clean = u32::from(lost) * 50 <= u32::from(sent).max(1)
            && delivered.is_some_and(|kbps| kbps >= 0.9 * pace_f);
        let periodic = self.probe_pending.take() == Some(pace);
        let previous = self.probed_kbps();
        if !periodic {
            self.probe_at = Some(now);
        }
        let media = self.sent_kbps().unwrap_or(0.0);
        self.train_room = delivered.map(|kbps| kbps + media);
        if clean {
            let link = pace_f + media;
            self.probed = Some((link.max(self.probed_kbps().unwrap_or(0.0)), now));
        } else if let Some(kbps) = delivered {
            self.probed = Some((kbps.min(pace_f), now));
        }
        match (self.burst_cap, clean) {
            (Some(cap), true) if periodic => {
                self.probe_interval = PROBE_INTERVAL;
                self.train_fails = 0;
                if self.natural_pace > 0.0 && pace_f >= self.natural_pace {
                    self.burst_cap = None;
                    self.raised = None;
                    self.burst_snapshot = None;
                    self.burst_failures = 0.0;
                } else {
                    self.raised = Some((cap, now));
                    self.burst_cap = Some(pace_f.max(cap));
                }
            }
            (Some(_), false) if periodic => {
                self.probe_interval = (self.probe_interval * 2).min(PROBE_MAX_INTERVAL);
                self.train_fails += 1;
            }
            (None, true) if periodic => {
                self.probe_interval = PROBE_INTERVAL;
                let now_probed = self.probed_kbps().unwrap_or(0.0);
                if self.distrusted.is_some_and(|before| now_probed >= before) {
                    self.distrusted = None;
                } else if self.distrusted.is_none()
                    && now_probed < previous.unwrap_or(0.0) * RAMP_MIN_GAIN
                {
                    self.ramp = false;
                }
            }
            (None, false) if periodic => {
                self.probe_interval = (self.probe_interval * 2).min(PROBE_MAX_INTERVAL);
                if self.distrusted.is_none() {
                    self.ramp = false;
                    let delivered = self.probed_kbps().unwrap_or(0.0);
                    if let Some(previous) = previous.filter(|previous| *previous > delivered) {
                        self.probed = Some((previous, now));
                    }
                }
            }
            (cap, false) if !periodic && (cap.is_none() || self.burst_cut_at.is_none()) => {
                if let Some(kbps) = delivered.filter(|_| lost > 1) {
                    let floor = f64::from(self.config.min_kbps) / BURST_TARGET_SHARE;
                    let cap = (kbps * 0.95).max(floor).max(cap.unwrap_or(0.0));
                    self.burst_cap = Some(cap);
                    self.estimate = self.estimate.min(cap * BURST_TARGET_SHARE);
                    self.loss_estimate = self.loss_estimate.min(cap * BURST_TARGET_SHARE);
                    self.probe_at = Some(now);
                    self.probe_interval = PROBE_INTERVAL * 4;
                }
            }
            _ => {}
        }
    }
}
