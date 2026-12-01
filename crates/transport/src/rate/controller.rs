use std::collections::VecDeque;
use std::time::{Duration, Instant};

use super::{MIN_RATE_SPAN, PROBE_INTERVAL, RateConfig, RateController};

impl RateController {
    pub fn new(config: RateConfig) -> Self {
        let max = config.max_kbps.max(config.min_kbps);
        let config = RateConfig {
            max_kbps: max,
            start_kbps: config.start_kbps.clamp(config.min_kbps, max),
            ..config
        };
        Self {
            config,
            estimate: f64::from(config.start_kbps),
            loss_estimate: f64::from(config.start_kbps),
            loss_window: VecDeque::new(),
            throughput: VecDeque::new(),
            output: config.start_kbps,
            last_output_change: None,
            base: VecDeque::new(),
            recent: VecDeque::new(),
            queue_ms: 0.0,
            previous_queue_ms: 0.0,
            instant_queue_ms: 0.0,
            previous_instant_queue_ms: 0.0,
            queue_at: None,
            loss: 0.0,
            last_adjust: None,
            last_loss_cut: None,
            last_loss_grow: None,
            hold_until: None,
            burst_cap: None,
            natural_pace: 0.0,
            burst_cut_at: None,
            probe_interval: PROBE_INTERVAL,
            probe_at: None,
            probe_pending: None,
            raised: None,
            probed: None,
            distrusted: None,
            ramp: true,
            train_fails: 0,
            train_at: None,
            train_room: None,
            last_cut: None,
            burst_failures: 0.0,
            burst_snapshot: None,
            loss_objects: 0,
            inherent_loss: 0.0,
        }
    }

    pub fn note_pace(&mut self, kbps: u32) {
        self.natural_pace = f64::from(kbps);
    }

    pub fn burst_cap_kbps(&self) -> Option<u32> {
        self.burst_cap.map(|cap| cap.round().max(1.0) as u32)
    }

    pub fn inherent_loss(&self) -> f64 {
        self.inherent_loss
    }

    pub fn probed_kbps(&self) -> Option<f64> {
        self.probed.map(|(kbps, _)| kbps)
    }

    pub fn probe_interval(&self) -> Duration {
        self.probe_interval
    }

    pub fn config(&self) -> RateConfig {
        self.config
    }

    pub fn set_max_kbps(&mut self, max_kbps: u32) {
        let max = max_kbps.max(1);
        self.config.min_kbps = self.config.min_kbps.min(max);
        self.config.max_kbps = max;
        self.config.start_kbps = self.config.start_kbps.clamp(self.config.min_kbps, max);
        let cap = f64::from(max);
        self.estimate = self.estimate.min(cap);
        self.loss_estimate = self.loss_estimate.min(cap);
        self.output = self.output.clamp(self.config.min_kbps, max);
    }

    pub fn restart(&mut self, kbps: u32) {
        let kbps = kbps.clamp(self.config.min_kbps, self.config.max_kbps);
        self.estimate = f64::from(kbps);
        self.loss_estimate = f64::from(kbps);
        self.output = kbps;
        self.last_output_change = None;
    }

    pub fn target_kbps(&self) -> u32 {
        self.output
    }

    pub fn estimate_kbps(&self) -> f64 {
        self.estimate.min(self.loss_estimate)
    }

    pub fn base_owd_us(&self) -> Option<i64> {
        self.base.iter().map(|(_, owd)| *owd).min()
    }

    pub fn queue_delay(&self) -> Duration {
        Duration::from_secs_f64(self.queue_ms.max(0.0) / 1000.0)
    }

    pub fn queue_delay_now(&self) -> Duration {
        Duration::from_secs_f64(self.instant_queue_ms.max(0.0) / 1000.0)
    }

    pub fn queue_delay_at(&self, now: Instant) -> Duration {
        let age = self
            .queue_at
            .map_or(Duration::MAX, |at| now.saturating_duration_since(at));
        self.queue_delay_now().saturating_sub(age)
    }

    pub fn loss(&self) -> f64 {
        self.loss
    }

    pub fn delivered_kbps(&self) -> Option<f64> {
        self.window_rates().map(|(_, delivered)| delivered)
    }

    pub fn sent_kbps(&self) -> Option<f64> {
        self.window_rates().map(|(sent, _)| sent)
    }

    pub(super) fn window_rates(&self) -> Option<(f64, f64)> {
        let (&(first, _, _), &(last, _, _)) = (self.throughput.front()?, self.throughput.back()?);
        let span = last.saturating_duration_since(first);
        if span < MIN_RATE_SPAN {
            return None;
        }
        let (received, sent) = self
            .throughput
            .iter()
            .skip(1)
            .fold((0u64, 0u64), |(r, s), &(_, received, sent)| {
                (r + received, s + sent)
            });
        let kbps = |bytes: u64| bytes as f64 * 8.0 / 1000.0 / span.as_secs_f64();
        Some((kbps(sent), kbps(received)))
    }
}
