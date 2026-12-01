use std::time::Duration;

use super::FramePacer;

fn accepted(fps: u32, hz: f64, seconds: f64, jitter: Duration) -> usize {
    let mut pacer = FramePacer::new(fps);
    let frames = (hz * seconds) as usize;
    (0..frames)
        .filter(|&i| {
            let base = Duration::from_secs_f64(i as f64 / hz);
            let at = if i % 2 == 0 {
                base + jitter
            } else {
                base.saturating_sub(jitter)
            };
            pacer.accept(at)
        })
        .count()
}

fn accepted_random(fps: u32, hz: f64, seconds: f64, jitter: Duration) -> usize {
    let mut pacer = FramePacer::new(fps);
    let mut seed = 0x2545_f491_4f6c_dd1d_u64;
    let frames = (hz * seconds) as usize;
    let spread = jitter.as_secs_f64();
    (0..frames)
        .filter(|&i| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            let unit = (seed >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0;
            let at = (i as f64 / hz + spread * unit).max(0.0);
            pacer.accept(Duration::from_secs_f64(at))
        })
        .count()
}

#[test]
fn a_faster_monitor_gives_the_requested_cadence() {
    for hz in [144.0, 120.0, 165.0, 240.0] {
        let got = accepted(60, hz, 10.0, Duration::ZERO);
        assert!((598..=601).contains(&got), "{hz} Hz: {got} in 10 s");
    }
    assert!((1198..=1201).contains(&accepted(120, 144.0, 10.0, Duration::ZERO)));
    for hz in [144.0, 165.0, 170.0, 240.0] {
        for fps in [30u32, 60, 120] {
            let want = fps as usize * 10;
            let got = accepted(fps, hz, 10.0, Duration::from_micros(300));
            assert!(
                got.abs_diff(want) <= 2,
                "{fps} fps at {hz} Hz: {got} in 10 s"
            );
        }
    }
}

#[test]
fn a_source_at_the_same_rate_with_jitter_loses_nothing() {
    let got = accepted(60, 60.0, 10.0, Duration::from_micros(800));
    assert_eq!(got, 600);
}

#[test]
fn a_source_at_the_same_rate_with_wide_jitter_loses_nothing() {
    for jitter_ms in [2, 3, 4] {
        let got = accepted_random(60, 60.0, 10.0, Duration::from_millis(jitter_ms));
        assert!(
            got >= 598,
            "60 Hz with ±{jitter_ms} ms: {got} of 600 in 10 s"
        );
    }
    let got = accepted_random(60, 59.94, 10.0, Duration::from_millis(3));
    assert!(got >= 597, "59.94 Hz with ±3 ms: {got} in 10 s");
}

#[test]
fn a_slightly_faster_source_gives_the_requested_cadence() {
    for hz in [61.0, 64.0, 65.0, 75.0] {
        let got = accepted(60, hz, 10.0, Duration::ZERO);
        assert!((598..=601).contains(&got), "{hz} Hz: {got} in 10 s");
        let got = accepted_random(60, hz, 10.0, Duration::from_millis(2));
        assert!(
            (595..=601).contains(&got),
            "{hz} Hz with ±2 ms: {got} in 10 s"
        );
    }
}

#[test]
fn a_slower_source_passes_through() {
    assert_eq!(accepted(60, 30.0, 10.0, Duration::ZERO), 300);
}

#[test]
fn after_a_pause_the_cadence_restarts() {
    let mut pacer = FramePacer::new(60);
    assert!(pacer.accept(Duration::ZERO));
    assert!(pacer.accept(Duration::from_millis(1000)));
    assert!(!pacer.accept(Duration::from_millis(1007)));
    assert!(pacer.accept(Duration::from_millis(1017)));
}
