use super::*;

fn converge(audio_ms: i64) -> (AvStats, Vec<f64>) {
    let mut sync = AvSync::new();
    let base = Instant::now();
    let mut adjust = 0i64;
    let mut trace = Vec::new();
    let mut next_video = Duration::ZERO;
    for tick in 0..600u32 {
        let at = Duration::from_millis(u64::from(tick) * 10);
        while next_video <= at {
            let captured = base + next_video;
            sync.on_video(captured, captured + Duration::from_millis(60));
            next_video += Duration::from_micros(16_667);
        }
        let captured = base + at;
        let latency = Duration::from_millis((audio_ms + adjust).max(0) as u64);
        sync.on_audio(captured, captured + latency);
        if tick % 10 == 9 {
            adjust = i64::from(sync.recommend());
            trace.push(sync.offset_ms().unwrap_or(0.0));
        }
    }
    (sync.stats(), trace)
}

#[test]
fn converges_with_an_injected_30_ms_offset() {
    let (early, trace) = converge(30);
    println!("audio early: {early:?}\n{trace:?}");
    assert_eq!(early.adjust_ms, 30, "{early:?}");
    assert!(early.offset_ms.abs() < 10.0, "{early:?}");
    let (late, _) = converge(90);
    println!("audio late: {late:?}");
    assert_eq!(late.adjust_ms, -30, "{late:?}");
    assert!(late.offset_ms.abs() < 10.0, "{late:?}");
}

#[test]
fn the_adjustment_stops_at_what_the_buffer_can_do() {
    let mut sync = AvSync::new();
    sync.set_limits(-10, 200);
    let base = Instant::now();
    sync.on_video(base, base + Duration::from_millis(10));
    for _ in 0..20 {
        sync.on_audio(base, base + Duration::from_millis(60));
        sync.recommend();
    }
    assert_eq!(sync.adjust_ms(), -10, "it does not trim more than it can");
    assert!(
        sync.offset_ms().is_some_and(|ms| ms > 40.0),
        "the average stays real"
    );
}

#[test]
fn the_audio_waits_for_the_video_at_most_the_maximum_delay() {
    let mut sync = AvSync::new();
    sync.set_limits(-10, 200);
    let base = Instant::now();
    sync.on_video(base, base + Duration::from_millis(170));
    let mut adjust = 0;
    for _ in 0..40 {
        let latency = Duration::from_millis(20 + adjust as u64);
        sync.on_audio(base, base + latency);
        adjust = sync.recommend();
    }
    assert_eq!(
        Duration::from_millis(adjust as u64),
        DEFAULT_MAX_DELAY,
        "{:?}",
        sync.stats()
    );
    sync.set_max_delay(Duration::from_millis(30));
    assert_eq!(sync.recommend(), 30);
    assert_eq!(sync.max_delay(), Duration::from_millis(30));
    sync.set_max_delay(Duration::ZERO);
    assert_eq!(sync.recommend(), 0, "never delaying the audio");
}

#[test]
fn already_in_sync_stays_put() {
    let (stats, _) = converge(60);
    assert_eq!(stats.adjust_ms, 0);
    assert!(stats.p95_abs_ms < 1.0, "{stats:?}");
    assert_eq!(stats.samples, OFFSET_WINDOW);
}

#[test]
fn audio_without_nearby_video_is_ignored() {
    let mut sync = AvSync::new();
    let base = Instant::now();
    assert_eq!(sync.on_audio(base, base), None);
    sync.on_video(base, base + Duration::from_millis(50));
    let far = base + Duration::from_secs(1);
    assert_eq!(sync.on_audio(far, far), None);
    assert_eq!(
        sync.on_audio(
            base + Duration::from_millis(5),
            base + Duration::from_millis(51)
        ),
        Some(-4_000)
    );
    assert_eq!(
        sync.recommend(),
        0,
        "-4 ms falls in the dead band (half a frame)"
    );
    assert_eq!(sync.stats().samples, 1);
}
