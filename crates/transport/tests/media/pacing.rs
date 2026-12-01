use std::time::Duration;

use coroom_transport::media::{
    FRAME_PACING_SHARE, KEYFRAME_PACING_INTERVALS, PACING_GAIN, PROBE_MAX_PACE_KBPS, PacingConfig,
    pacing_duration, pacing_pace,
};

use crate::packets::INTERVAL;

fn spread(bytes: usize, kbps: u32, interval: Duration, pacing: &PacingConfig) -> Duration {
    pacing_duration(bytes, kbps, interval, false, false, false, pacing)
}

fn keyframe(bytes: usize, kbps: u32, interval: Duration, headroom: bool) -> Duration {
    pacing_duration(
        bytes,
        kbps,
        interval,
        true,
        headroom,
        false,
        &PacingConfig::default(),
    )
}

fn assert_near(actual: Duration, micros: i64) {
    assert!(
        (actual.as_micros() as i64 - micros).abs() < 20,
        "{actual:?}"
    );
}

#[test]
fn pacing_follows_the_measured_rate_and_the_share_of_the_interval() {
    let pacing = PacingConfig::default();
    assert_near(spread(40_000, 70_000, INTERVAL, &pacing), 4_571);
    assert_eq!(
        spread(40_000, 10_000, INTERVAL, &pacing),
        INTERVAL.mul_f64(FRAME_PACING_SHARE)
    );
    assert_eq!(keyframe(300_000, 70_000, INTERVAL, false), INTERVAL * 2);
    assert_eq!(keyframe(300_000, 70_000, INTERVAL, true), INTERVAL);
    let wide = PacingConfig {
        share: 0.8,
        keyframe_intervals: 1.5,
        ..pacing
    };
    assert_eq!(
        spread(40_000, 10_000, INTERVAL, &wide),
        INTERVAL.mul_f64(0.8)
    );
    assert_eq!(
        pacing_duration(300_000, 70_000, INTERVAL, true, false, false, &wide),
        INTERVAL.mul_f64(1.5)
    );
    assert!(pacing.keyframe_intervals <= f64::from(KEYFRAME_PACING_INTERVALS));
    assert!(pacing.keyframe_intervals_measured <= pacing.keyframe_intervals);
}

#[test]
fn the_pacing_pace_follows_the_probe_above_the_bitrate_cap() {
    let gain = PACING_GAIN;
    assert_eq!(pacing_pace(10_000, None, 0.0, gain), (12_500, false));
    assert_eq!(pacing_pace(10_000, None, 10_000.0, gain), (12_500, false));
    assert_eq!(
        pacing_pace(10_000, Some(10_000), 10_000.0, gain),
        (12_500, false)
    );
    assert_eq!(
        pacing_pace(10_000, Some(100_000), 0.0, gain),
        (70_000, true)
    );
    assert_eq!(
        pacing_pace(10_000, Some(200_000), 0.0, gain).0,
        PROBE_MAX_PACE_KBPS
    );
    assert_eq!(
        pacing_pace(10_000, None, 150_000.0, gain).0,
        PROBE_MAX_PACE_KBPS
    );
    assert_eq!(pacing_pace(10_000, None, 30_000.0, gain), (30_000, true));
    assert_eq!(pacing_pace(10_000, None, 20_000.0, gain), (20_000, false));
    assert_eq!(pacing_pace(4_000, None, 0.0, gain), (5_000, false));
    assert_eq!(pacing_pace(4_000, Some(100_000), 0.0, gain), (70_000, true));

    let pacing = PacingConfig::default();
    let interval_60 = INTERVAL;
    let share_60 = interval_60.mul_f64(FRAME_PACING_SHARE);
    assert_eq!(spread(21_000, 12_500, interval_60, &pacing), share_60);
    let fast = spread(21_000, 70_000, interval_60, &pacing);
    assert_near(fast, 2_400);
    assert!(fast < share_60);
    let interval_30 = Duration::from_micros(33_333);
    let clipped = spread(42_000, 12_500, interval_30, &pacing);
    assert_eq!(clipped, interval_30.mul_f64(FRAME_PACING_SHARE));
    assert_near(clipped, 10_000);
    assert_near(spread(42_000, 70_000, interval_30, &pacing), 4_800);
    assert_near(keyframe(120_000, 70_000, interval_60, true), 13_714);
    assert_eq!(
        keyframe(300_000, PROBE_MAX_PACE_KBPS, interval_60, true),
        interval_60
    );
}

#[test]
fn pacing_follows_the_rate_and_is_capped_per_frame() {
    let interval = Duration::from_micros(8_333);
    let pacing = PacingConfig::default();
    let share = interval.mul_f64(FRAME_PACING_SHARE);
    let normal = spread(2_000, 20_000, interval, &pacing);
    assert!((normal.as_secs_f64() - 0.0008).abs() < 1e-6, "{normal:?}");
    assert_eq!(spread(100_000, 20_000, interval, &pacing), share);
    assert_eq!(keyframe(400_000, 20_000, interval, false), interval * 2);
    assert!(spread(1_200, 80_000, interval, &pacing) < Duration::from_micros(150));
    assert_eq!(spread(1_200, 0, interval, &pacing), share);
}
