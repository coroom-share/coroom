use crate::media::PROBE_MAX_PACE_KBPS;

use super::*;

#[test]
fn after_congestion_without_a_cap_the_link_is_probed_again() {
    let start = Instant::now();
    let mut controller = RateController::new(RateConfig {
        min_kbps: 1_000,
        max_kbps: 50_000,
        start_kbps: 8_000,
    });
    controller.on_probe(start, 40_000, Some(40_000), 0, 64);
    controller.restart(28_000);
    let mut probes = 0;
    let step = |controller: &mut RateController, probes: &mut u32, tick: u32, owd: i64| {
        let now = start + TICK * tick;
        if let Some(pace) = controller.probe_due(now) {
            *probes += 1;
            let delivered = pace.min(40_000);
            let lost = if pace > 40_000 { 4 } else { 0 };
            controller.on_probe(now, pace, Some(delivered), lost, 16);
        }
        run_with_usage(controller, start, tick..tick + 1, |_| owd, 0.0, 0.25);
    };
    for tick in 0..40 {
        step(&mut controller, &mut probes, tick, 20);
    }
    assert_eq!(probes, 1, "without congestion, only the ramp probe");
    let before = controller.target_kbps();
    assert!(before >= 27_000, "starts at the measured rate: {before}");
    for tick in 40..60 {
        step(&mut controller, &mut probes, tick, 80);
    }
    let cut = controller.target_kbps();
    assert!(cut < before / 2, "cuts: {before} → {cut}");
    for tick in 60..660 {
        step(&mut controller, &mut probes, tick, 20);
    }
    let recovered = controller.target_kbps();
    assert!(probes > 0, "probes again after the congestion");
    assert!(
        recovered >= before * 9 / 10,
        "returns to the earlier rate: {before} → {cut} → {recovered}"
    );
    let settled = probes;
    for tick in 660..900 {
        step(&mut controller, &mut probes, tick, 20);
    }
    assert_eq!(
        probes, settled,
        "stops probing once the measured rate is recovered"
    );
}

#[test]
fn an_underestimated_start_settles_within_five_seconds() {
    let start = Instant::now();
    let mut controller = RateController::new(RateConfig {
        min_kbps: 1_000,
        max_kbps: 100_000,
        start_kbps: 8_000,
    });
    let link = 90_000u32;
    controller.on_probe(start, 100_000, Some(46_000), 0, 64);
    controller.restart(32_200);
    let settle = (link as f64 * PROBE_START_SHARE * 0.9) as u32;
    let mut settled_at = None;
    let mut probes = 0;
    for tick in 0..200u32 {
        let now = start + TICK * tick;
        if let Some(pace) = controller.probe_due(now) {
            probes += 1;
            let (delivered, lost) = if pace <= link { (pace, 0) } else { (link, 2) };
            controller.on_probe(now, pace, Some(delivered), lost, 16);
        }
        run_with_usage(&mut controller, start, tick..tick + 1, |_| 20, 0.0, 0.42);
        if settled_at.is_none() && controller.target_kbps() >= settle {
            settled_at = Some(TICK * tick);
        }
    }
    let settled_at = settled_at.expect("reaches what the path carries");
    assert!(
        settled_at <= Duration::from_secs(5),
        "settles in {settled_at:?} (target {})",
        controller.target_kbps()
    );
    assert!(
        controller.target_kbps() <= link,
        "does not exceed the link: {}",
        controller.target_kbps()
    );
    assert!(probes <= 3, "a few probes and it stops: {probes}");
}

#[test]
fn a_start_measured_at_the_train_maximum_is_not_probed_again() {
    let start = Instant::now();
    let mut controller = RateController::new(RateConfig {
        min_kbps: 1_000,
        max_kbps: 150_000,
        start_kbps: 8_000,
    });
    controller.on_probe(start, PROBE_MAX_PACE_KBPS, Some(103_000), 0, 64);
    controller.restart(72_100);
    for tick in 0..200u32 {
        assert_eq!(
            controller.probe_due(start + TICK * tick),
            None,
            "tick {tick}"
        );
        run_with_usage(&mut controller, start, tick..tick + 1, |_| 1, 0.0, 0.42);
    }
    let blind = (72_100.0 * 1.05 * 1.05) as u32 + 1;
    assert!(
        controller.target_kbps() <= blind,
        "{}",
        controller.target_kbps()
    );
}
