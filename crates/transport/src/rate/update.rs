use std::time::{Duration, Instant};

use super::{
    ADJUST_PERIOD, BURST_HOLD, BURST_TARGET_SHARE, DELIVERED_CUT, DELIVERED_HEADROOM, FAST_QUEUE,
    HOLD_AFTER_CUT, LOSS_CUT, LOSS_GROW, LOSS_PERIOD, PROBE_START_SHARE, QUEUE_THRESHOLD,
    RateController, RateInput, UTILIZATION,
};

impl RateController {
    pub fn update(&mut self, now: Instant, input: RateInput<'_>) -> u32 {
        self.update_queue(now, input.owd_us);
        self.update_loss(now, input.loss_fraction, input.sent_objects);
        self.update_throughput(now, input.received_bytes, input.sent_bytes);

        let threshold = QUEUE_THRESHOLD.as_secs_f64() * 1000.0;
        let fast_ms = FAST_QUEUE.as_secs_f64() * 1000.0;
        let fast = self.instant_queue_ms > fast_ms && self.previous_instant_queue_ms > fast_ms;
        let growing = self.queue_ms > self.previous_queue_ms;
        let queue =
            fast || (self.queue_ms > threshold && (growing || self.queue_ms > 2.0 * threshold));
        let due = |last: Option<Instant>, period: Duration| {
            last.is_none_or(|at| now.saturating_duration_since(at) >= period)
        };
        let rates = self.window_rates();
        let delivered = rates.map(|(_, delivered)| delivered);
        let utilized = |target: f64| rates.is_none_or(|(sent, _)| sent >= UTILIZATION * target);
        let burst_limit = self
            .burst_cap
            .map_or(f64::INFINITY, |cap| cap * BURST_TARGET_SHARE);
        let probed = self
            .probed_kbps()
            .map_or(0.0, |kbps| kbps * PROBE_START_SHARE);
        let grow_cap = |from: f64| {
            delivered
                .map_or(f64::INFINITY, |delivered| {
                    (delivered * DELIVERED_HEADROOM).max(probed).max(from)
                })
                .min(burst_limit.max(from))
        };
        let held = self.hold_until.is_some_and(|until| now < until);

        if queue {
            if due(self.last_adjust, ADJUST_PERIOD) {
                let queue_ms = if fast {
                    self.queue_ms
                        .max(self.instant_queue_ms.min(self.previous_instant_queue_ms))
                } else {
                    self.queue_ms
                };
                let excess = (queue_ms - threshold) / threshold;
                let cut = (0.05 + 0.10 * excess).clamp(0.05, 0.40);
                let mut next = self.estimate * (1.0 - cut);
                if utilized(self.estimate)
                    && let Some(delivered) = delivered
                {
                    next = next.min(delivered * DELIVERED_CUT);
                }
                self.distrust_probe(self.estimate);
                self.estimate = next;
                self.last_adjust = Some(now);
                self.hold_until = Some(now + HOLD_AFTER_CUT);
            }
        } else if input.ecn_ce > 0 {
            if due(self.last_adjust, ADJUST_PERIOD) {
                self.distrust_probe(self.estimate);
                self.estimate *= 0.90;
                self.last_adjust = Some(now);
                self.hold_until = Some(now + HOLD_AFTER_CUT);
            }
        } else if self.queue_ms < threshold / 2.0 && due(self.last_adjust, ADJUST_PERIOD) {
            if !held {
                self.estimate = (self.estimate * 1.05).min(grow_cap(self.estimate));
            }
            self.last_adjust = Some(now);
        }
        let in_use = utilized(self.estimate.min(self.loss_estimate));
        self.update_burst(now, in_use);
        let burst_pending = self.last_cut.is_some()
            && self
                .burst_cut_at
                .is_some_and(|at| now.saturating_duration_since(at) < BURST_HOLD);
        if self.loss > LOSS_CUT && !burst_pending {
            if due(self.last_loss_cut, LOSS_PERIOD) {
                let current = self.estimate.min(self.loss_estimate);
                self.distrust_probe(current);
                self.loss_estimate = current * (1.0 - 0.5 * self.loss);
                self.last_loss_cut = Some(now);
            }
        } else if self.loss < LOSS_GROW && due(self.last_loss_grow, ADJUST_PERIOD) {
            self.loss_estimate = (self.loss_estimate * 1.05).min(grow_cap(self.loss_estimate));
            self.last_loss_grow = Some(now);
        }
        let (min, max) = (
            f64::from(self.config.min_kbps),
            f64::from(self.config.max_kbps),
        );
        self.estimate = self.estimate.clamp(min, max);
        self.loss_estimate = self.loss_estimate.clamp(min, max);
        self.previous_queue_ms = self.queue_ms;
        self.update_output(now);
        self.output
    }
}
