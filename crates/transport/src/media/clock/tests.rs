use std::time::Duration;

use super::{CLOCK_SAMPLES, Clock, MAX_OFFSET_SLEW_US_PER_S, OFFSET_WINDOW};

#[test]
fn clock_estimates_rtt_and_offset() {
    let mut clock = Clock::new();
    let base = clock.origin;
    let t = 1_000;
    let t_recv = t + 10_000 + 50_000;
    clock.on_pong(base + Duration::from_micros(t + 20_000), t, t_recv);
    assert_eq!(clock.rtt(), Some(Duration::from_millis(20)));
    assert_eq!(clock.offset_us(), Some(50_000));
    assert_eq!(
        clock.remote_us_i32(base + Duration::from_micros(100_000)),
        None
    );
    for i in 1..CLOCK_SAMPLES as u64 {
        let t = 1_000 + i * 100_000;
        clock.on_pong(
            base + Duration::from_micros(t + 20_000),
            t,
            t + 10_000 + 50_000,
        );
    }
    let remote = clock.remote_us_i32(base + Duration::from_micros(100_000));
    assert_eq!(remote, Some(150_000));
}

#[test]
fn clock_offset_does_not_follow_the_jitter() {
    let mut clock = Clock::new();
    let base = clock.origin;
    let truth: i64 = 50_000;
    let mut state = 0x2545_f491_4f6c_dd1du64;
    let mut previous: Option<i64> = None;
    let mut worst_step = 0i64;
    for i in 0..300u64 {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        let up = state % 20_000;
        let down = (state >> 20) % 20_000;
        let t = 1_000 + i * 1_000_000;
        let t_recv = (t + 10_000 + up) as i64 + truth;
        clock.on_pong(
            base + Duration::from_micros(t + 20_000 + up + down),
            t,
            t_recv as u64,
        );
        let Some(offset) = clock.remote_us_i32(base).map(i64::from) else {
            continue;
        };
        if let Some(previous) = previous {
            worst_step = worst_step.max((offset - previous).abs());
        }
        previous = Some(offset);
    }
    assert!(
        worst_step <= (MAX_OFFSET_SLEW_US_PER_S * 1.04).ceil() as i64 + 1,
        "the offset jumped {worst_step} µs in one second"
    );
    let offset = clock.offset_us().unwrap();
    assert!(
        (offset - truth).abs() < 5_000,
        "offset {offset} far from {truth}"
    );
}

#[test]
fn clock_offset_follows_a_real_drift() {
    let mut clock = Clock::new();
    let base = clock.origin;
    for i in 0..600u64 {
        let t = 1_000 + i * 1_000_000;
        let truth = 50_000 + (i * 50) as i64;
        let t_recv = (t + 10_000) as i64 + truth;
        clock.on_pong(base + Duration::from_micros(t + 20_000), t, t_recv as u64);
    }
    let truth = 50_000 + 599 * 50;
    let offset = clock.offset_us().unwrap();
    assert!(
        (truth - offset).abs() <= (OFFSET_WINDOW as i64) * 50 + 100,
        "offset {offset}, actual {truth}"
    );
}
