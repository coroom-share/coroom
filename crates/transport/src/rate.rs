use std::collections::VecDeque;
use std::time::{Duration, Instant};

mod burst;
mod config;
mod congestion;
mod consts;
mod controller;
mod measure;
mod probe;
mod probe_result;
mod update;
mod window;

pub use config::{RateConfig, RateInput};
pub use congestion::{Congestion, CongestionShared, MediaController, MediaControllerFactory};
pub use consts::*;
pub use window::{
    ACK_DELAY_ALLOWANCE, MIN_WINDOW, OUTAGE_ALLOWANCE, WINDOW_RTT_FACTOR, controller_window,
    media_window,
};

#[derive(Debug, Clone, Copy)]
struct BurstCut {
    loss: f64,
    objects: u64,
    ratio: f64,
    lost_since: f64,
    sent_since: u64,
}

#[derive(Debug, Clone, Copy)]
struct BurstSnapshot {
    lost: f64,
    sent: u64,
    cap: Option<f64>,
    estimate: f64,
    loss_estimate: f64,
}

#[derive(Debug, Clone)]
pub struct RateController {
    config: RateConfig,
    estimate: f64,
    loss_estimate: f64,
    loss_window: VecDeque<(Instant, f64, u64)>,
    throughput: VecDeque<(Instant, u64, u64)>,
    output: u32,
    last_output_change: Option<Instant>,
    base: VecDeque<(Instant, i64)>,
    recent: VecDeque<(Instant, i64)>,
    queue_ms: f64,
    previous_queue_ms: f64,
    instant_queue_ms: f64,
    previous_instant_queue_ms: f64,
    queue_at: Option<Instant>,
    loss: f64,
    last_adjust: Option<Instant>,
    last_loss_cut: Option<Instant>,
    last_loss_grow: Option<Instant>,
    hold_until: Option<Instant>,
    burst_cap: Option<f64>,
    natural_pace: f64,
    burst_cut_at: Option<Instant>,
    probe_interval: Duration,
    probe_at: Option<Instant>,
    probe_pending: Option<u32>,
    raised: Option<(f64, Instant)>,
    probed: Option<(f64, Instant)>,
    distrusted: Option<f64>,
    ramp: bool,
    train_fails: u32,
    train_at: Option<Instant>,
    train_room: Option<f64>,
    last_cut: Option<BurstCut>,
    burst_failures: f64,
    burst_snapshot: Option<BurstSnapshot>,
    loss_objects: u64,
    inherent_loss: f64,
}

#[cfg(test)]
mod tests;
