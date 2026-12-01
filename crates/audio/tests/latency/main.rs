mod measure;

use std::time::Duration;

use coroom_audio::{DEVICE_LATENCY, FRAME_DURATION};
use coroom_testkit::timing_assert;
use measure::{Run, Sample, measure};

const FRAMES: u32 = 250;
const WARMUP: usize = 150;
const ATTEMPTS: usize = 2;
const STALL: Duration = Duration::from_millis(5);
const BUDGET_MS: f64 = 36.0;

fn percentile(sorted: &[f64], p: f64) -> f64 {
    let rank = ((p / 100.0 * sorted.len() as f64).ceil() as usize).clamp(1, sorted.len());
    sorted[rank - 1]
}

fn ms(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1000.0
}

fn clean_measure(phase_ms: u64) -> (Run, bool) {
    let mut last = None;
    for attempt in 1..=ATTEMPTS {
        let run = measure(Duration::from_millis(phase_ms));
        let stall = run.capture_late.max(run.device_late);
        if stall <= STALL && run.device_underruns == 0 {
            return (run, true);
        }
        println!(
            "phase {phase_ms} ms, attempt {attempt}: the capture woke up to {:.1} ms late and \
             the device {:.1} ms ({} underruns): it is the scheduler, repeating",
            ms(run.capture_late),
            ms(run.device_late),
            run.device_underruns
        );
        last = Some(run);
    }
    let run = last.expect("at least one attempt");
    timing_assert!(
        false,
        "phase {phase_ms} ms: the machine does not allow measuring: in {ATTEMPTS} attempts a \
         thread woke more than {} ms late (capture {:.1} ms, device {:.1} ms, {} device \
         underruns); its times are not checked",
        ms(STALL),
        ms(run.capture_late),
        ms(run.device_late),
        run.device_underruns
    );
    (run, false)
}

fn stage(samples: &[Sample], pick: impl Fn(&Sample) -> Duration) -> (f64, f64) {
    let mut values: Vec<f64> = samples.iter().map(|s| ms(pick(s))).collect();
    values.sort_by(f64::total_cmp);
    (percentile(&values, 50.0), percentile(&values, 95.0))
}

#[test]
fn capture_to_ear_stays_within_the_audio_budget() {
    let floor = ms(FRAME_DURATION + DEVICE_LATENCY);
    for phase_ms in [0, 9] {
        let (run, clean) = clean_measure(phase_ms);
        let samples = &run.samples[WARMUP.min(run.samples.len())..];
        assert!(
            !samples.is_empty(),
            "phase {phase_ms} ms: no frame played after the warm-up ({} of {FRAMES} in \
             total)",
            run.samples.len()
        );
        let mut latencies: Vec<f64> = samples
            .iter()
            .map(|s| ms(s.played.duration_since(s.captured)))
            .collect();
        latencies.sort_by(f64::total_cmp);
        let (p50, p95, max) = (
            percentile(&latencies, 50.0),
            percentile(&latencies, 95.0),
            latencies[latencies.len() - 1],
        );
        let received = stage(samples, |s| s.arrived.saturating_duration_since(s.captured));
        let decided = stage(samples, |s| s.decided.saturating_duration_since(s.arrived));
        let played = stage(samples, |s| s.played.saturating_duration_since(s.decided));
        println!(
            "phase {phase_ms} ms: capture -> plays p50 {p50:.1} ms, p95 {p95:.1} ms, max \
             {max:.1} ms ({} frames; floor {floor:.0} ms)\n  capture -> received p50 {:.1}, p95 \
             {:.1} ms; received -> decided p50 {:.1}, p95 {:.1} ms; decided -> plays p50 {:.1}, \
             p95 {:.1} ms\n  threads: capture up to {:.2} ms late, device up to {:.2} ms; \
             jitter buffer: target {:.1} ms, jitter p99 {:.2} ms, {} trims, {} \
             stretches, {} concealed",
            samples.len(),
            received.0,
            received.1,
            decided.0,
            decided.1,
            played.0,
            played.1,
            ms(run.capture_late),
            ms(run.device_late),
            run.jitter.target_ms,
            run.jitter.jitter_p99_ms,
            run.jitter.trimmed,
            run.jitter.stretched,
            run.jitter.concealed,
        );
        assert!(
            latencies[0] >= ms(FRAME_DURATION) - 0.5,
            "phase {phase_ms} ms: plays before the frame is captured: {latencies:?}"
        );
        if !clean {
            continue;
        }
        timing_assert!(
            samples.len() as u32 > FRAMES * 9 / 10 - WARMUP as u32,
            "phase {phase_ms} ms: {} frames of {FRAMES} played",
            run.samples.len()
        );
        timing_assert!(
            latencies[0] >= floor - 0.5,
            "phase {phase_ms} ms: below the {floor:.0} ms floor: minimum {:.1} ms",
            latencies[0]
        );
        timing_assert!(
            p95 <= BUDGET_MS,
            "phase {phase_ms} ms: p95 {p95:.1} ms > {BUDGET_MS} ms"
        );
        timing_assert!(
            run.jitter.concealed == 0 && run.jitter.stretched <= 1 && run.jitter.trimmed <= 3,
            "phase {phase_ms} ms: the jitter buffer touched the queue in steady state: {:?}",
            run.jitter
        );
    }
}
