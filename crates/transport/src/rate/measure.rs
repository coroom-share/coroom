use std::collections::VecDeque;
use std::time::Instant;

use super::{
    BASE_WINDOW, LOSS_WINDOW, MAX_LOSS_REPORTS, OUTPUT_PERIOD, OUTPUT_STEP, QUEUE_WINDOW,
    RATE_WINDOW, RateController,
};

impl RateController {
    pub(super) fn update_loss(&mut self, now: Instant, fraction: f64, sent: u64) {
        if sent > 0 {
            let lost = fraction.clamp(0.0, 1.0) * sent as f64;
            self.loss_window.push_back((now, lost, sent));
            if let Some(cut) = &mut self.last_cut {
                cut.lost_since += lost;
                cut.sent_since += sent;
            }
            if let Some(snapshot) = &mut self.burst_snapshot {
                snapshot.lost += lost;
                snapshot.sent += sent;
            }
        }
        while self.loss_window.len() > MAX_LOSS_REPORTS {
            self.loss_window.pop_front();
        }
        while self
            .loss_window
            .front()
            .is_some_and(|&(at, _, _)| now.saturating_duration_since(at) > LOSS_WINDOW)
        {
            self.loss_window.pop_front();
        }
        let (lost, sent) = self
            .loss_window
            .iter()
            .fold((0.0, 0u64), |(lost, sent), &(_, l, s)| (lost + l, sent + s));
        if sent > 0 {
            self.loss = lost / sent as f64;
        }
        self.loss_objects = sent;
    }

    pub(super) fn update_throughput(&mut self, now: Instant, received: u64, sent: u64) {
        self.throughput.push_back((now, received, sent));
        while self.throughput.len() > MAX_LOSS_REPORTS {
            self.throughput.pop_front();
        }
        while self.throughput.len() > 1
            && self
                .throughput
                .get(1)
                .is_some_and(|&(at, _, _)| now.saturating_duration_since(at) > RATE_WINDOW)
        {
            self.throughput.pop_front();
        }
    }

    pub(super) fn update_queue(&mut self, now: Instant, owd_us: &[i64]) {
        let Some(minimum) = owd_us.iter().copied().min() else {
            return;
        };
        for (window, keep) in [
            (&mut self.base, BASE_WINDOW),
            (&mut self.recent, QUEUE_WINDOW),
        ] {
            window.push_back((now, minimum));
            while window
                .front()
                .is_some_and(|(at, _)| now.saturating_duration_since(*at) > keep)
            {
                window.pop_front();
            }
        }
        let floor = |window: &VecDeque<(Instant, i64)>| {
            window.iter().map(|(_, owd)| *owd).min().unwrap_or(minimum)
        };
        let base = floor(&self.base);
        let queue_ms = (floor(&self.recent) - base).max(0) as f64 / 1000.0;
        self.queue_ms = 0.7 * self.queue_ms + 0.3 * queue_ms;
        self.previous_instant_queue_ms = self.instant_queue_ms;
        self.instant_queue_ms = (minimum - base).max(0) as f64 / 1000.0;
        self.queue_at = Some(now);
    }

    pub(super) fn update_output(&mut self, now: Instant) {
        let candidate = self.estimate_kbps().round() as u32;
        if candidate == self.output {
            return;
        }
        let change =
            (f64::from(candidate) - f64::from(self.output)).abs() / f64::from(self.output.max(1));
        let elapsed = self
            .last_output_change
            .is_none_or(|at| now.saturating_duration_since(at) >= OUTPUT_PERIOD);
        if change >= OUTPUT_STEP || elapsed {
            self.output = candidate;
            self.last_output_change = Some(now);
        }
    }
}
