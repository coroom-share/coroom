use std::time::Duration;

use tokio::time::Instant;

use super::{MAX_TIMER_LAG, TimerLag};

#[test]
fn the_measured_timer_lag_decides_when_waiting_is_worth_it() {
    let lag = TimerLag::new();
    let now = Instant::now();
    assert_eq!(lag.get(), Duration::ZERO);
    assert!(!lag.worth_waiting(now, now + Duration::from_micros(400)));
    assert!(lag.worth_waiting(now, now + Duration::from_micros(600)));
    for _ in 0..4 {
        lag.observe(now, now + Duration::from_millis(3));
    }
    let measured = lag.get();
    assert!(
        measured > Duration::from_micros(2_000) && measured < Duration::from_millis(3),
        "{measured:?}"
    );
    assert!(!lag.worth_waiting(now, now + Duration::from_millis(2)));
    assert!(lag.worth_waiting(now, now + Duration::from_millis(4)));
    lag.observe(now + Duration::from_millis(1), now);
    assert!(lag.get() < measured);
    let before = lag.get();
    lag.decay();
    assert!(lag.get() < before && lag.get() > before.mul_f64(0.8));
    for _ in 0..40 {
        lag.decay();
    }
    assert!(lag.worth_waiting(now, now + Duration::from_micros(600)));
    for _ in 0..50 {
        lag.observe(now, now + Duration::from_secs(1));
    }
    assert!(lag.get() <= MAX_TIMER_LAG);
}
