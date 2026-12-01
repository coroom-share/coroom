use super::*;

#[test]
fn a_policed_link_settles_in_five_seconds_without_a_sawtooth() {
    let start = Instant::now();
    let mut controller = RateController::new(RateConfig {
        min_kbps: 500,
        max_kbps: 50_000,
        start_kbps: 6_000,
    });
    startup_probes(&mut controller, start, 10_000.0);
    let mut target = controller.target_kbps();
    let run = simulate(&mut controller, start, 0..1200, |_| 10_000.0, &mut target);
    let lossy_after_5s = run[100..].iter().filter(|(_, loss)| *loss > 0.051).count();
    assert_eq!(lossy_after_5s, 0, "loss after 5 s");
    let settled = run[100..].iter().map(|(target, _)| *target);
    let (low, high) = settled.fold((u32::MAX, 0), |(lo, hi), t| (lo.min(t), hi.max(t)));
    assert!(
        low >= 5_000 && high <= 7_500,
        "target between {low} and {high}"
    );
    assert!(controller.burst_cap_kbps().is_some());
    assert!(
        controller.probe_interval() > PROBE_INTERVAL,
        "probes get spaced out"
    );
    assert!(controller.inherent_loss() < 0.01);
}

#[test]
fn a_lossy_start_probe_sets_the_ceiling_before_any_video() {
    let start = Instant::now();
    let mut controller = RateController::new(RateConfig {
        min_kbps: 500,
        max_kbps: 500_000,
        start_kbps: 8_000,
    });
    controller.restart(70_000);
    controller.on_probe(start, 100_000, Some(28_000), 46, 64);
    let cap = controller.burst_cap_kbps().expect("ceiling");
    assert!((26_000..=28_000).contains(&cap), "{cap}");
    let mut target = controller.target_kbps();
    let run = simulate(&mut controller, start, 0..200, |_| 28_000.0, &mut target);
    assert!(run.iter().all(|(_, loss)| *loss <= 0.05), "{run:?}");
    assert!(target > 15_000, "{target}");
}

#[test]
fn probes_raise_the_ceiling_and_a_failed_raise_returns_to_it() {
    let start = Instant::now();
    let mut controller = RateController::new(RateConfig {
        min_kbps: 500,
        max_kbps: 12_000,
        start_kbps: 6_000,
    });
    let mut target = 6_000;
    let run = simulate(
        &mut controller,
        start,
        0..1600,
        |tick| if tick < 200 { 10_000.0 } else { 100_000.0 },
        &mut target,
    );
    assert_eq!(
        controller.burst_cap_kbps(),
        None,
        "the ceiling is not needed"
    );
    assert!(run[300..].iter().all(|(_, loss)| *loss <= 0.05));
    assert_eq!(target, 12_000);

    let mut controller = RateController::new(RateConfig {
        min_kbps: 500,
        max_kbps: 50_000,
        start_kbps: 6_000,
    });
    startup_probes(&mut controller, start, 10_000.0);
    let mut target = controller.target_kbps();
    simulate(&mut controller, start, 0..400, |_| 10_000.0, &mut target);
    let before = controller.burst_cap_kbps().expect("ceiling");
    let now = start + TICK * 400;
    controller.probe_pending = Some((f64::from(before) * PROBE_STEP) as u32);
    let pace = controller.probe_pending.expect("probe");
    controller.on_probe(now, pace, Some(pace), 0, 64);
    assert!(controller.burst_cap_kbps().expect("ceiling") > before);
    let run = simulate(&mut controller, start, 400..600, |_| 10_000.0, &mut target);
    assert_eq!(
        controller.burst_cap_kbps(),
        Some(before),
        "returns to the remembered ceiling"
    );
    assert!(run.iter().filter(|(_, loss)| *loss > 0.0).count() <= 25);
}

#[test]
fn rising_loss_after_a_cut_is_not_a_success() {
    let start = Instant::now();
    let mut controller = RateController::new(RateConfig {
        min_kbps: 500,
        max_kbps: 50_000,
        start_kbps: 10_000,
    });
    controller.burst_failures = 1.0;
    controller.last_cut = Some(BurstCut {
        loss: 0.05,
        objects: 2_000,
        ratio: 0.85,
        lost_since: 0.0,
        sent_since: 0,
    });
    controller.burst_cut_at = Some(start);
    for tick in 0..7u32 {
        controller.update(
            start + TICK * (tick + 21),
            RateInput {
                owd_us: &[20_000],
                loss_fraction: 0.20,
                sent_objects: 100,
                ecn_ce: 0,
                received_bytes: 80_000,
                sent_bytes: 100_000,
            },
        );
    }
    assert!(
        controller.burst_failures >= 1.0,
        "does not subtract: {}",
        controller.burst_failures
    );
}
