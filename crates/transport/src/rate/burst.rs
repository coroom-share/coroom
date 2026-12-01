use std::time::Instant;

use super::{
    BURST_CHECKS, BURST_CUT, BURST_HOLD, BURST_TARGET_SHARE, BurstCut, BurstSnapshot, CHECK_MARGIN,
    LOSS_CUT, LOSS_GROW, MIN_CHECK_OBJECTS, PROBE_GUARD, PROBE_MAX_INTERVAL, RAISE_VERIFY,
    RateController,
};

impl RateController {
    pub(super) fn update_burst(&mut self, now: Instant, utilized: bool) {
        let since = |at: Option<Instant>| at.map(|at| now.saturating_duration_since(at));
        if since(self.burst_cut_at).is_some_and(|elapsed| elapsed < BURST_HOLD) {
            return;
        }
        if self
            .raised
            .is_some_and(|(_, at)| now.saturating_duration_since(at) >= RAISE_VERIFY)
        {
            self.raised = None;
        }
        let (loss, objects) = match &self.last_cut {
            Some(cut) if cut.sent_since > 0 => {
                (cut.lost_since / cut.sent_since as f64, cut.sent_since)
            }
            _ => (self.loss, self.loss_objects),
        };
        let p = loss.max(self.inherent_loss).min(0.5);
        let noise = 2.0 * (p * (1.0 - p) / objects.max(1) as f64).sqrt();
        let excess = loss - self.inherent_loss - noise;
        if let Some(cut) = self.last_cut {
            if cut.sent_since < MIN_CHECK_OBJECTS {
                return;
            }
            self.last_cut = None;
            if self.check_cut(now, cut, loss, objects, noise) {
                return;
            }
        }
        let probing = self.burst_cap.is_some()
            && since(self.train_at).is_some_and(|elapsed| elapsed < PROBE_GUARD);
        if excess > LOSS_GROW / 2.0 && utilized && !probing {
            self.cut_burst(now, loss, objects);
            return;
        }
        if loss < self.inherent_loss / 2.0 {
            self.inherent_loss = self.inherent_loss * 0.998 + loss * 0.002;
        }
    }

    fn check_cut(
        &mut self,
        now: Instant,
        cut: BurstCut,
        loss: f64,
        objects: u64,
        noise: f64,
    ) -> bool {
        let predicted = (1.0 - (1.0 - cut.loss) / cut.ratio).max(0.0);
        let pooled = ((cut.loss + loss) / 2.0).min(0.5);
        let spread = 2.0
            * (pooled
                * (1.0 - pooled)
                * (1.0 / cut.objects.max(1) as f64 + 1.0 / objects.max(1) as f64))
                .sqrt();
        let met = loss - self.inherent_loss <= predicted + noise + CHECK_MARGIN;
        let rose = loss - cut.loss > spread;
        let dropped = cut.loss - loss > spread;
        if met {
            self.note_burst_success();
            return false;
        }
        if rose || dropped {
            return false;
        }
        self.burst_failures += 1.0;
        if self.burst_failures >= BURST_CHECKS {
            let mean = self
                .burst_snapshot
                .map_or(loss, |snapshot| snapshot.lost / snapshot.sent.max(1) as f64);
            self.inherent_loss = self.inherent_loss.max(mean.max(loss).min(LOSS_CUT));
            if let Some(snapshot) = self.burst_snapshot.take() {
                self.burst_cap = snapshot.cap;
                self.estimate = self.estimate.max(snapshot.estimate);
                self.loss_estimate = self.loss_estimate.max(snapshot.loss_estimate);
            }
            self.burst_failures = 0.0;
            self.burst_cut_at = Some(now);
            return true;
        }
        self.last_cut = Some(BurstCut {
            lost_since: 0.0,
            sent_since: 0,
            ..cut
        });
        true
    }

    fn cut_burst(&mut self, now: Instant, loss: f64, objects: u64) {
        if let Some((previous, _)) = self.raised.take() {
            self.burst_cap = Some(previous);
            self.loss_estimate = self.loss_estimate.min(previous * BURST_TARGET_SHARE);
            self.estimate = self.estimate.min(previous * BURST_TARGET_SHARE);
            self.probe_interval = (self.probe_interval * 2).min(PROBE_MAX_INTERVAL);
            self.burst_cut_at = Some(now);
            return;
        }
        if self.burst_snapshot.is_none() {
            self.burst_snapshot = Some(BurstSnapshot {
                lost: 0.0,
                sent: 0,
                cap: self.burst_cap,
                estimate: self.estimate,
                loss_estimate: self.loss_estimate,
            });
        }
        let natural = if self.natural_pace > 0.0 {
            self.natural_pace
        } else {
            self.estimate.min(self.loss_estimate) / BURST_TARGET_SHARE
        };
        let base = self.burst_cap.map_or(natural, |cap| cap.min(natural));
        let ratio = BURST_CUT.min((1.0 - loss) * 0.95);
        let floor = f64::from(self.config.min_kbps) / BURST_TARGET_SHARE;
        let cap = (base * ratio).max(floor);
        self.last_cut = Some(BurstCut {
            loss,
            objects,
            ratio: (cap / base).min(1.0),
            lost_since: 0.0,
            sent_since: 0,
        });
        self.burst_cap = Some(cap);
        self.loss_estimate = self.loss_estimate.min(cap * BURST_TARGET_SHARE);
        self.estimate = self.estimate.min(cap * BURST_TARGET_SHARE);
        self.burst_cut_at = Some(now);
    }

    fn note_burst_success(&mut self) {
        self.burst_failures = (self.burst_failures - 0.5).max(0.0);
        if self.burst_failures == 0.0 {
            self.burst_snapshot = None;
        }
    }
}
