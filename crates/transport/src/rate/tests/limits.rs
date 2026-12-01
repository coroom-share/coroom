use super::*;

#[test]
fn the_maximum_changes_while_running() {
    let start = Instant::now();
    let mut controller = RateController::new(RateConfig {
        min_kbps: 1_000,
        max_kbps: 10_000,
        start_kbps: 5_000,
    });
    let calm = run(&mut controller, start, 0..40, |_| 20, 0.0);
    let peak = *calm.last().expect("samples");
    assert!(peak > 9_000, "gets close to the maximum: {peak}");
    controller.set_max_kbps(4_000);
    assert!(
        controller.target_kbps() <= 4_000,
        "lowering the maximum lowers the target at once"
    );
    let lowered = run(&mut controller, start, 40..60, |_| 20, 0.0);
    assert!(lowered.iter().all(|&kbps| kbps <= 4_000), "{lowered:?}");
    controller.set_max_kbps(20_000);
    let raised = run(&mut controller, start, 60..120, |_| 20, 0.0);
    assert!(
        *raised.last().expect("samples") > 10_000.max(peak),
        "raising it lets the target grow above the old one: {raised:?}"
    );
    controller.set_max_kbps(500);
    assert_eq!(
        controller.config().min_kbps,
        500,
        "the minimum does not exceed the maximum"
    );
    assert_eq!(controller.target_kbps(), 500);
}

#[test]
fn rising_owd_lowers_the_bitrate_and_it_recovers_afterwards() {
    let start = Instant::now();
    let mut controller = RateController::new(RateConfig {
        min_kbps: 500,
        max_kbps: 20_000,
        start_kbps: 6_000,
    });
    let calm = run(&mut controller, start, 0..40, |_| 20, 0.0);
    let peak = *calm.last().expect("samples");
    assert!(peak > 6_000, "must grow without a queue: {peak}");
    let congested = run(
        &mut controller,
        start,
        40..70,
        |t| 20 + 2 * i64::from(t - 39),
        0.0,
    );
    let bottom = *congested.last().expect("samples");
    assert!(
        f64::from(bottom) < f64::from(peak) * 0.6,
        "must drop with the queue: {peak} → {bottom}"
    );
    let recovered = run(&mut controller, start, 70..170, |_| 20, 0.0);
    let end = *recovered.last().expect("samples");
    assert!(
        f64::from(end) > f64::from(bottom) * 1.5,
        "must recover: {bottom} → {end}"
    );
    assert!(end <= 20_000);
}

#[test]
fn heavy_loss_without_queue_cuts_like_gcc() {
    let start = Instant::now();
    let mut controller = RateController::new(RateConfig {
        min_kbps: 500,
        max_kbps: 20_000,
        start_kbps: 10_000,
    });
    let rates = run(&mut controller, start, 0..40, |_| 15, 0.20);
    assert!(*rates.last().expect("samples") < 7_000, "{rates:?}");
    assert!(rates.iter().all(|&rate| rate >= 500));
}

#[test]
fn output_hysteresis_limits_small_changes_to_once_per_second() {
    let start = Instant::now();
    let mut controller = RateController::new(RateConfig {
        min_kbps: 500,
        max_kbps: 100_000,
        start_kbps: 10_000,
    });
    let rates = run(&mut controller, start, 0..60, |_| 20, 0.0);
    let changes: Vec<_> = rates
        .windows(2)
        .enumerate()
        .filter(|(_, pair)| pair[0] != pair[1])
        .map(|(tick, pair)| (tick as u32 + 1, pair[0], pair[1]))
        .collect();
    for window in changes.windows(2) {
        let (t0, _, _) = window[0];
        let (t1, from, to) = window[1];
        let step = (f64::from(to) - f64::from(from)).abs() / f64::from(from);
        assert!(
            step >= OUTPUT_STEP || TICK * (t1 - t0) >= OUTPUT_PERIOD,
            "small change before 1 s: {changes:?}"
        );
    }
    assert!(!changes.is_empty());
}

#[test]
fn bitrate_stays_within_limits() {
    let start = Instant::now();
    let mut controller = RateController::new(RateConfig {
        min_kbps: 1_000,
        max_kbps: 4_000,
        start_kbps: 50_000,
    });
    assert_eq!(controller.target_kbps(), 4_000);
    let rates = run(
        &mut controller,
        start,
        0..400,
        |t| i64::from(t % 50) * 4,
        0.3,
    );
    assert!(rates.iter().all(|&rate| (1_000..=4_000).contains(&rate)));
}
