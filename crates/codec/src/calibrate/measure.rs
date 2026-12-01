use std::collections::VecDeque;
use std::time::{Duration, Instant};

use super::{
    CalibrationResult, ENCODE_BUDGET, FRAMES, MIN_SAMPLES, OPEN_LIMIT, PEAK_FRAMES, WARMUP,
    hard_frame, synthetic_frame,
};
use crate::{Backend, Encoder, EncoderConfig};

pub fn calibrate(candidates: &[Backend], config: &EncoderConfig) -> Vec<CalibrationResult> {
    candidates
        .iter()
        .map(|&backend| {
            let owned = *config;
            let open = move || -> Result<Box<dyn Encoder>, String> {
                let mut encoder = crate::select::create_encoder(owned.codec, backend)
                    .map_err(|err| err.to_string())?;
                encoder.configure(&owned).map_err(|err| err.to_string())?;
                Ok(encoder)
            };
            measure(backend, config, open)
        })
        .collect()
}

pub fn measure(
    backend: Backend,
    config: &EncoderConfig,
    open: impl FnOnce() -> Result<Box<dyn Encoder>, String> + Send + 'static,
) -> CalibrationResult {
    let dropped = |note: String| CalibrationResult {
        backend,
        opened: false,
        p50: Duration::ZERO,
        p95: Duration::ZERO,
        kbit_s: 0,
        samples: 0,
        peak_ratio_milli: 0,
        note: Some(note),
    };
    let mut encoder = match open_within(OPEN_LIMIT, open) {
        Ok(encoder) => encoder,
        Err(err) => return dropped(err),
    };
    let mut pending: VecDeque<Instant> = VecDeque::new();
    let mut latencies: Vec<Duration> = Vec::with_capacity(FRAMES as usize);
    let mut bytes = 0usize;
    let mut out = Vec::new();
    let budget_start = Instant::now();
    for frame_id in 0..u64::from(FRAMES) {
        if budget_start.elapsed() > ENCODE_BUDGET && latencies.len() >= MIN_SAMPLES {
            break;
        }
        let frame = synthetic_frame(config.width, config.height, frame_id);
        let submitted = Instant::now();
        pending.push_back(submitted);
        match encoder.encode_into(&frame, &mut out) {
            Ok(Some(_)) => {
                let done = Instant::now();
                let since = pending.pop_front().unwrap_or(submitted);
                if frame_id >= u64::from(WARMUP) {
                    latencies.push(done.saturating_duration_since(since));
                    bytes += out.len();
                }
            }
            Ok(None) => {}
            Err(err) => return dropped(format!("failed to encode: {err}")),
        }
    }
    if latencies.len() < MIN_SAMPLES {
        return dropped(format!(
            "delivered {} measurable frames (minimum {MIN_SAMPLES})",
            latencies.len()
        ));
    }
    let interval_bytes =
        (f64::from(config.bitrate_kbps) * 1000.0 / 8.0 / f64::from(config.fps.max(1))).max(1.0);
    let mut peak = 0usize;
    for step in 0..PEAK_FRAMES {
        if step == 2 {
            encoder.request_keyframe();
        }
        let frame = hard_frame(config.width, config.height, u64::from(FRAMES) + step);
        match encoder.encode_into(&frame, &mut out) {
            Ok(Some(_)) => peak = peak.max(out.len()),
            Ok(None) => {}
            Err(err) => return dropped(format!("failed to encode the hard image: {err}")),
        }
    }
    let peak_ratio_milli = (peak as f64 / interval_bytes * 1000.0)
        .round()
        .min(f64::from(u32::MAX)) as u32;
    latencies.sort_unstable();
    let kbit_s = (bytes as u64 * 8 * u64::from(config.fps.max(1)) / latencies.len() as u64 / 1000)
        .min(u64::from(u32::MAX)) as u32;
    CalibrationResult {
        backend,
        opened: true,
        p50: percentile(&latencies, 50),
        p95: percentile(&latencies, 95),
        kbit_s,
        samples: latencies.len() as u32,
        peak_ratio_milli,
        note: None,
    }
}

pub(super) fn open_within(
    limit: Duration,
    open: impl FnOnce() -> Result<Box<dyn Encoder>, String> + Send + 'static,
) -> Result<Box<dyn Encoder>, String> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::Builder::new()
        .name("calibration".into())
        .spawn(move || {
            let _ = tx.send(open());
        })
        .map_err(|_| "could not open in a separate thread".to_owned())?;
    match rx.recv_timeout(limit) {
        Ok(Ok(encoder)) => Ok(encoder),
        Ok(Err(err)) => Err(format!("does not open: {err}")),
        Err(_) => Err(format!(
            "took more than {:.0} s to open (abandoned)",
            limit.as_secs_f64()
        )),
    }
}

pub(super) fn percentile(sorted: &[Duration], pct: usize) -> Duration {
    if sorted.is_empty() {
        return Duration::ZERO;
    }
    let index = (sorted.len() * pct).div_ceil(100).clamp(1, sorted.len()) - 1;
    sorted[index]
}

pub fn pick(results: &[CalibrationResult]) -> Option<&CalibrationResult> {
    results
        .iter()
        .filter(|result| result.opened)
        .min_by_key(|result| rank(result))
}

pub fn rank(result: &CalibrationResult) -> (bool, Duration, Duration) {
    (!result.fits(), result.p95, result.p50)
}
