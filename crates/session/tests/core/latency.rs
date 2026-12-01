use std::time::{Duration, Instant};

use coroom_session::latency::{LatencyLedger, STAGES, Stage, nearest_rank};

pub fn us(n: u64) -> Duration {
    Duration::from_micros(n)
}

pub fn mark_full(ledger: &LatencyLedger, id: u64, start: Instant, step: u64) {
    for (i, stage) in Stage::ALL.into_iter().enumerate() {
        ledger.mark(id, stage, start + us(step * i as u64));
    }
}

#[test]
fn nearest_rank_matches_the_definition() {
    let samples: Vec<u64> = (1..=100).collect();
    assert_eq!(nearest_rank(&samples, 50.0), 50);
    assert_eq!(nearest_rank(&samples, 95.0), 95);
    assert_eq!(nearest_rank(&samples, 99.0), 99);
    assert_eq!(nearest_rank(&samples, 100.0), 100);
    assert_eq!(nearest_rank(&[7], 50.0), 7);
    assert_eq!(nearest_rank(&[1, 2, 3, 4], 50.0), 2);
    assert_eq!(nearest_rank(&[], 50.0), 0);
}

#[test]
fn recent_fps_and_bitrate_follow_a_change_at_once() {
    let ledger = LatencyLedger::new();
    let now = Instant::now();
    let mut id = 0u64;
    let mut at = now - Duration::from_secs(3);
    while at < now - Duration::from_millis(1050) {
        id += 1;
        ledger.mark(id, Stage::Presented, at);
        ledger.record_encoded_bytes_at(10_000, at);
        at += Duration::from_micros(8_333);
    }
    let slow: Vec<Instant> = (0..30u64)
        .map(|i| now - Duration::from_millis(990) + Duration::from_micros(33_333 * i))
        .collect();
    for &at in &slow {
        id += 1;
        ledger.mark(id, Stage::Presented, at);
        ledger.record_encoded_bytes_at(5_000, at);
    }
    let summary = ledger.summary();
    let after = Instant::now();
    let window = LatencyLedger::RECENT.as_secs_f64();
    let surely_recent = slow
        .iter()
        .filter(|&&at| at > after - LatencyLedger::RECENT)
        .count() as f64;
    assert!(
        summary.fps_recent < summary.fps
            && summary.fps_recent >= surely_recent / window
            && summary.fps_recent <= 30.5,
        "live {} (at least {}) and window {}",
        summary.fps_recent,
        surely_recent / window,
        summary.fps
    );
    let surely_kbps = surely_recent * 5_000.0 * 8.0 / window / 1000.0;
    assert!(
        summary.bitrate_recent_kbps >= surely_kbps && summary.bitrate_recent_kbps <= 1_220.0,
        "{} kbit/s live (at least {surely_kbps})",
        summary.bitrate_recent_kbps
    );
    coroom_testkit::timing_assert!(
        (summary.fps_recent - 30.0).abs() < 0.5,
        "{} fps live, expected 30",
        summary.fps_recent
    );
    coroom_testkit::timing_assert!(
        (summary.bitrate_recent_kbps - 1_200.0).abs() < 1.0,
        "{} kbit/s live, expected 1200",
        summary.bitrate_recent_kbps
    );
    assert!(summary.fps > 70.0, "the window mixes: {}", summary.fps);
}

#[test]
fn percentiles_of_known_spans() {
    let ledger = LatencyLedger::new();
    let base = Instant::now();
    for id in 1..=100u64 {
        mark_full(&ledger, id, base + Duration::from_millis(id * 16), id);
    }
    let summary = ledger.summary();
    assert_eq!(summary.spans.len(), STAGES - 1);
    for (span, pair) in summary.spans.iter().zip(Stage::ALL.windows(2)) {
        assert_eq!((span.from, span.to), (pair[0], pair[1]));
        assert_eq!(span.samples, 100);
        assert_eq!(
            (span.p50_us, span.p95_us, span.p99_us, span.max_us),
            (50, 95, 99, 100)
        );
    }
    assert_eq!(
        (
            summary.total.p50_us,
            summary.total.p95_us,
            summary.total.p99_us,
            summary.total.max_us
        ),
        (350, 665, 693, 700)
    );
    assert_eq!(summary.frames_captured, 100);
    assert_eq!(summary.frames_presented, 100);
    assert_eq!(summary.drops_total, 0);
    assert!((summary.fps - 62.47).abs() < 0.1, "{}", summary.fps);
    assert!(ledger.timeline(50).unwrap().is_complete());
}

#[test]
fn the_window_forgets_old_frames() {
    let ledger = LatencyLedger::new();
    let base = Instant::now();
    let extra = 10u64;
    for id in 0..LatencyLedger::WINDOW as u64 + extra {
        let step = if id < extra { 1_000 } else { 1 };
        mark_full(&ledger, id, base, step);
    }
    let summary = ledger.summary();
    assert_eq!(summary.frames_in_window, LatencyLedger::WINDOW);
    assert_eq!(summary.total.max_us, 7, "the slow ones left the window");
    assert!(ledger.timeline(0).is_none());
    assert!(ledger.timeline(extra).is_some());
    ledger.mark(0, Stage::Presented, base);
    assert!(ledger.timeline(0).is_none());
    assert_eq!(
        summary.frames_captured,
        LatencyLedger::WINDOW as u64 + extra
    );
}

#[test]
fn marks_out_of_order_count_as_zero() {
    let ledger = LatencyLedger::new();
    let base = Instant::now();
    ledger.mark(1, Stage::Sent, base + us(10));
    ledger.mark(1, Stage::Received, base + us(5));
    let summary = ledger.summary();
    let span = summary.span_from(Stage::Sent).unwrap();
    assert_eq!((span.samples, span.max_us), (1, 0));
    assert_eq!(
        ledger
            .timeline(1)
            .unwrap()
            .span(Stage::Sent, Stage::Received),
        Some(Duration::ZERO)
    );
}

#[test]
fn drops_are_counted_per_stage() {
    let ledger = LatencyLedger::new();
    let base = Instant::now();
    for id in 0..20 {
        ledger.mark(id, Stage::Captured, base);
    }
    ledger.record_drop(Stage::Encoded);
    ledger.record_drop(Stage::Encoded);
    ledger.record_drop(Stage::Received);
    let summary = ledger.summary();
    assert_eq!(summary.drops[Stage::Encoded.index()].count, 2);
    assert_eq!(summary.drops[Stage::Received.index()].count, 1);
    assert_eq!(summary.drops_total, 3);
    assert!((summary.drop_ratio() - 0.15).abs() < 1e-9);
    assert_eq!(summary.total.samples, 0);
    assert_eq!(summary.fps, 0.0);
}

#[test]
fn bitrate_uses_the_encoded_bytes() {
    let ledger = LatencyLedger::new();
    let base = Instant::now();
    for i in 0..=10u64 {
        ledger.record_encoded_bytes_at(1_250, base + Duration::from_millis(i * 10));
    }
    let summary = ledger.summary();
    assert!((summary.bitrate_kbps - 1_000.0).abs() < 1e-6);
}
