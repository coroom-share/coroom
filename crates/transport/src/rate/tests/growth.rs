use super::*;

#[test]
fn the_target_does_not_grow_while_the_sender_barely_uses_it() {
    let start = Instant::now();
    let mut controller = RateController::new(RateConfig {
        min_kbps: 1_000,
        max_kbps: 50_000,
        start_kbps: 8_000,
    });
    let idle = run_with_usage(&mut controller, start, 0..100, |_| 20, 0.0, 0.2);
    let blind = (8_000.0 * 1.05 * 1.05) as u32 + 1;
    assert!(
        idle.iter().all(|&kbps| kbps <= blind),
        "no growth while the target is unused: {idle:?}"
    );
    assert_eq!(idle[20], idle[99], "{idle:?}");
    let busy = run(&mut controller, start, 100..160, |_| 20, 0.0);
    assert!(*busy.last().expect("samples") > 10_000, "{busy:?}");
}

#[test]
fn growth_is_bounded_by_what_the_receiver_gets() {
    let start = Instant::now();
    let mut controller = RateController::new(RateConfig {
        min_kbps: 1_000,
        max_kbps: 50_000,
        start_kbps: 8_000,
    });
    let mut peak = 0;
    for tick in 0..100u32 {
        let sent = bytes_per_tick(controller.target_kbps());
        let kbps = controller.update(
            start + TICK * tick,
            RateInput {
                owd_us: &[20_000],
                loss_fraction: 0.05,
                sent_objects: 10,
                ecn_ce: 0,
                received_bytes: sent * 6 / 10,
                sent_bytes: sent,
            },
        );
        peak = peak.max(kbps);
    }
    let delivered = controller.delivered_kbps().expect("window available");
    assert!(
        f64::from(peak) <= 8_000.0 * 1.06,
        "no growth above 1.25 × delivered: {peak} (delivered {delivered:.0})"
    );
    assert!((delivered - 0.6 * f64::from(controller.target_kbps())).abs() < 500.0);
}

#[test]
fn after_a_cut_the_target_holds_before_growing_again() {
    let start = Instant::now();
    let mut controller = RateController::new(RateConfig {
        min_kbps: 1_000,
        max_kbps: 50_000,
        start_kbps: 10_000,
    });
    run(&mut controller, start, 0..19, |_| 20, 0.0);
    let before = controller.target_kbps();
    let cut = run(&mut controller, start, 19..21, |_| 80, 0.0);
    assert_eq!(cut[0], before, "a single report is not enough");
    assert!(cut[1] < before, "cuts on the second: {before} → {}", cut[1]);
    let floor = controller.estimate_kbps();
    let hold_ticks = (HOLD_AFTER_CUT.as_millis() / TICK.as_millis()) as u32;
    run(&mut controller, start, 21..20 + hold_ticks, |_| 20, 0.0);
    assert!(
        controller.estimate_kbps() <= floor + 1.0,
        "no growth during the hold: {floor} → {}",
        controller.estimate_kbps()
    );
    run(
        &mut controller,
        start,
        20 + hold_ticks..40 + hold_ticks,
        |_| 20,
        0.0,
    );
    assert!(controller.estimate_kbps() > floor * 1.2);
}

#[test]
fn restart_moves_both_estimates_within_the_limits() {
    let mut controller = RateController::new(RateConfig::default());
    controller.restart(30_000);
    assert_eq!(controller.target_kbps(), 30_000);
    assert_eq!(controller.estimate_kbps(), 30_000.0);
    controller.restart(90_000);
    assert_eq!(controller.target_kbps(), 50_000, "not above the maximum");
    controller.restart(10);
    assert_eq!(controller.target_kbps(), 1_000, "nor below the minimum");
}

#[test]
fn the_rate_window_measures_sent_and_delivered() {
    let start = Instant::now();
    let mut controller = RateController::new(RateConfig::default());
    assert_eq!(controller.delivered_kbps(), None, "no window yet");
    for tick in 0..10u32 {
        controller.update(
            start + TICK * tick,
            RateInput {
                owd_us: &[20_000],
                sent_objects: 10,
                received_bytes: 40_000,
                sent_bytes: 50_000,
                ..RateInput::default()
            },
        );
    }
    let sent = controller.sent_kbps().expect("window");
    let delivered = controller.delivered_kbps().expect("window");
    assert!((sent - 8_000.0).abs() < 1.0, "{sent}");
    assert!((delivered - 6_400.0).abs() < 1.0, "{delivered}");
}
