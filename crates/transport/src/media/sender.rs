use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::pacing::PacingConfig;
use super::timer::TimerLag;
use super::{DEFAULT_FRAME_INTERVAL, interval_us};
use crate::quic::PeerConnection;
use crate::rate::{RateConfig, RateController};

mod control;
mod feedback;
mod frame;
mod nack;
mod plan;
mod probe;
mod state;

use state::SenderState;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MediaSenderConfig {
    pub frame_interval: Duration,
    pub rate: RateConfig,
    pub pacing: PacingConfig,
}

impl Default for MediaSenderConfig {
    fn default() -> Self {
        Self {
            frame_interval: DEFAULT_FRAME_INTERVAL,
            rate: RateConfig::default(),
            pacing: PacingConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SendReport {
    pub sources: usize,
    pub repairs: usize,
    pub bytes: usize,
}

#[derive(Debug)]
pub struct MediaSender {
    conn: PeerConnection,
    config: MediaSenderConfig,
    max_kbps: AtomicU32,
    frame_interval_us: AtomicU64,
    next_train: AtomicU32,
    timer_lag: Arc<TimerLag>,
    state: Mutex<SenderState>,
}

impl MediaSender {
    pub fn new(conn: PeerConnection, config: MediaSenderConfig) -> Self {
        Self::with_clock_origin(conn, config, Instant::now())
    }

    pub fn with_clock_origin(
        conn: PeerConnection,
        config: MediaSenderConfig,
        origin: Instant,
    ) -> Self {
        conn.set_target_kbps(RateController::new(config.rate).target_kbps());
        Self {
            conn,
            frame_interval_us: AtomicU64::new(interval_us(config.frame_interval)),
            config,
            max_kbps: AtomicU32::new(0),
            next_train: AtomicU32::new(1),
            timer_lag: Arc::new(TimerLag::new()),
            state: Mutex::new(SenderState::new(origin)),
        }
    }

    pub fn clock_us(&self, at: Instant) -> u64 {
        self.state.lock().map_or(0, |state| state.clock.at_us(at))
    }

    pub fn connection(&self) -> &PeerConnection {
        &self.conn
    }

    pub fn set_max_kbps(&self, max_kbps: u32) {
        self.max_kbps.store(max_kbps.max(1), Ordering::Release);
        if let Ok(mut state) = self.state.lock() {
            for source in &mut state.sources {
                source.rate.set_max_kbps(max_kbps);
            }
        }
    }

    pub fn set_frame_interval(&self, interval: Duration) {
        self.frame_interval_us
            .store(interval_us(interval), Ordering::Release);
    }

    pub fn frame_interval(&self) -> Duration {
        Duration::from_micros(self.frame_interval_us.load(Ordering::Acquire))
    }

    fn rate_config(&self) -> RateConfig {
        let mut rate = RateController::new(self.config.rate);
        let max = self.max_kbps.load(Ordering::Acquire);
        if max > 0 {
            rate.set_max_kbps(max);
        }
        rate.config()
    }

    fn start_kbps(&self) -> u32 {
        self.rate_config().start_kbps
    }

    pub fn set_epoch_hint(&self, epoch_hint: u16) {
        if let Ok(mut state) = self.state.lock() {
            state.epoch_hint = epoch_hint;
        }
    }

    pub fn set_repair_ratio(&self, ratio: f64) {
        if let Ok(mut state) = self.state.lock() {
            state.repair_ratio = ratio.clamp(0.0, 1.0);
        }
    }

    pub fn repair_ratio(&self) -> f64 {
        self.state.lock().map_or(0.0, |state| state.repair_ratio)
    }

    pub fn target_kbps(&self) -> u32 {
        let start = || RateController::new(self.rate_config()).target_kbps();
        self.state.lock().map_or_else(
            |_| start(),
            |state| {
                state
                    .limiting()
                    .map_or_else(start, |source| source.rate.target_kbps())
            },
        )
    }

    pub fn queue_delay(&self, now: Instant) -> Duration {
        self.state.lock().map_or(Duration::ZERO, |state| {
            state
                .limiting()
                .map_or(Duration::ZERO, |source| source.rate.queue_delay_at(now))
        })
    }

    pub fn rate(&self) -> Option<RateController> {
        let state = self.state.lock().ok()?;
        Some(state.limiting().map_or_else(
            || RateController::new(self.rate_config()),
            |source| source.rate.clone(),
        ))
    }

    pub fn path_loss(&self) -> Option<f64> {
        let state = self.state.lock().ok()?;
        state
            .sources
            .iter()
            .map(|source| source.rate.loss())
            .reduce(f64::max)
    }

    pub fn source_target_kbps(&self, source: u64) -> Option<u32> {
        let state = self.state.lock().ok()?;
        state.source(source).map(|s| s.rate.target_kbps())
    }
}
