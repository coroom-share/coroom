use std::time::Duration;

use super::limits::MAX_DEADLINE_INTERVALS;
use super::probe::PROBE_MAX_PACE_KBPS;
use crate::rate::PROBE_START_SHARE;

pub const PACING_GAIN: f64 = 1.25;

pub const FRAME_PACING_SHARE: f64 = 0.3;

pub const DEFAULT_KEYFRAME_PACING_INTERVALS: f64 = 2.0;

pub const DEFAULT_KEYFRAME_PACING_INTERVALS_MEASURED: f64 = 1.0;

pub const KEYFRAME_HEADROOM: f64 = 2.0;

pub const KEYFRAME_PACING_INTERVALS: u32 = 2;

pub const NACK_BURST: usize = 8;

pub const CAPPED_INTERVALS: f64 = 0.85;

pub const CAPPED_KEYFRAME_INTERVALS: f64 = MAX_DEADLINE_INTERVALS - 1.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PacingConfig {
    pub gain: f64,
    pub share: f64,
    pub keyframe_intervals: f64,
    pub keyframe_intervals_measured: f64,
}

impl Default for PacingConfig {
    fn default() -> Self {
        Self {
            gain: PACING_GAIN,
            share: FRAME_PACING_SHARE,
            keyframe_intervals: DEFAULT_KEYFRAME_PACING_INTERVALS,
            keyframe_intervals_measured: DEFAULT_KEYFRAME_PACING_INTERVALS_MEASURED,
        }
    }
}

impl PacingConfig {
    pub fn from_env() -> Self {
        let env = |name: &str, lo: f64, hi: f64| {
            std::env::var(name)
                .ok()
                .and_then(|value| value.trim().parse::<f64>().ok())
                .filter(|value| value.is_finite() && (lo..=hi).contains(value))
        };
        let defaults = Self::default();
        let max = f64::from(KEYFRAME_PACING_INTERVALS);
        Self {
            share: env("COROOM_PACING_SHARE", 0.05, 1.0).unwrap_or(defaults.share),
            keyframe_intervals: env("COROOM_KEYFRAME_PACING_INTERVALS", 0.25, max)
                .unwrap_or(defaults.keyframe_intervals),
            keyframe_intervals_measured: env(
                "COROOM_KEYFRAME_PACING_INTERVALS_MEASURED",
                0.25,
                max,
            )
            .unwrap_or(defaults.keyframe_intervals_measured),
            ..defaults
        }
    }
}

pub fn pacing_pace(
    target_kbps: u32,
    probe_kbps: Option<u32>,
    estimate_kbps: f64,
    gain: f64,
) -> (u32, bool) {
    let target = f64::from(target_kbps) * gain;
    let probe = probe_kbps.map_or(0.0, |kbps| f64::from(kbps) * PROBE_START_SHARE);
    let measured = probe.max(estimate_kbps);
    let pace = target.max(measured).min(f64::from(PROBE_MAX_PACE_KBPS));
    let headroom = measured >= target * KEYFRAME_HEADROOM;
    (pace.round().max(1.0) as u32, headroom)
}

pub fn pacing_duration(
    bytes: usize,
    pace_kbps: u32,
    interval: Duration,
    keyframe: bool,
    headroom: bool,
    capped: bool,
    pacing: &PacingConfig,
) -> Duration {
    let rate_bps = f64::from(pace_kbps.max(1)) * 1000.0;
    let spread = Duration::from_secs_f64(bytes as f64 * 8.0 / rate_bps);
    let intervals = match (capped, keyframe, headroom) {
        (true, true, _) => CAPPED_KEYFRAME_INTERVALS,
        (true, false, _) => CAPPED_INTERVALS,
        (false, true, true) => pacing.keyframe_intervals_measured,
        (false, true, false) => pacing.keyframe_intervals,
        (false, false, _) => pacing.share,
    };
    spread.min(interval.mul_f64(intervals))
}
