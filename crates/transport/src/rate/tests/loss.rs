use super::*;

#[test]
fn low_random_wifi_loss_does_not_sink_the_bitrate() {
    let start = Instant::now();
    let mut controller = RateController::new(RateConfig {
        min_kbps: 500,
        max_kbps: 50_000,
        start_kbps: 20_000,
    });
    let mut next = xorshift(0x5EED);
    let mut lowest = u32::MAX;
    for tick in 0..600u32 {
        let lost = (0..100).filter(|_| next() % 1000 < 8).count();
        let target = controller.update(
            start + TICK * tick,
            RateInput {
                owd_us: &[20_000],
                loss_fraction: lost as f64 / 100.0,
                sent_objects: 100,
                ecn_ce: 0,
                received_bytes: 100_000,
                sent_bytes: 100_000,
            },
        );
        if tick >= 20 {
            lowest = lowest.min(target);
        }
    }
    assert!(lowest >= 18_000, "dropped to {lowest}");
}

#[test]
fn random_loss_and_jitter_without_queue_hold_the_bitrate() {
    for (loss, jitter_ms) in [(0.02, 10i64), (0.05, 20)] {
        let start = Instant::now();
        let mut controller = RateController::new(RateConfig {
            min_kbps: 150,
            max_kbps: 1_500,
            start_kbps: 1_500,
        });
        let mut next = xorshift(0x5EED);
        let mut lowest = u32::MAX;
        let mut last = 0;
        for tick in 0..600u32 {
            let queue = if (200..220).contains(&tick) {
                40_000
            } else {
                0
            };
            let mut jitter =
                || (next() % (2 * jitter_ms as u64 * 1000 + 1)) as i64 - jitter_ms * 1000;
            let owd = [30_000 + queue + jitter(), 30_000 + queue + jitter()];
            let samples = if tick % 2 == 0 { &owd[..1] } else { &owd[..] };
            let lost = (0..10)
                .filter(|_| (next() % 10_000) < (loss * 10_000.0) as u64)
                .count();
            last = controller.update(
                start + TICK * tick,
                RateInput {
                    owd_us: samples,
                    loss_fraction: lost as f64 / 10.0,
                    sent_objects: 10,
                    ecn_ce: 0,
                    received_bytes: 10_000,
                    sent_bytes: 10_000,
                },
            );
            if tick == 199 {
                assert!(
                    last >= 1_200,
                    "{loss} loss and ±{jitter_ms} ms: {last} kbit/s before the queue, \
                     measured loss {:.3}",
                    controller.loss()
                );
            }
            lowest = lowest.min(last);
        }
        assert!(lowest < 1_200, "the queue cuts: {lowest}");
        assert!(
            last >= 1_200,
            "{loss} loss and ±{jitter_ms} ms: {last} kbit/s at the end, queue {:?}",
            controller.queue_delay()
        );
    }
}

#[test]
fn the_loss_is_measured_over_a_window_of_reports() {
    let start = Instant::now();
    let mut controller = RateController::new(RateConfig::default());
    for tick in 0..20u32 {
        let lost = if tick == 10 { 0.3 } else { 0.0 };
        controller.update(
            start + TICK * tick,
            RateInput {
                owd_us: &[20_000],
                loss_fraction: lost,
                sent_objects: 10,
                ..RateInput::default()
            },
        );
    }
    assert!(
        (controller.loss() - 0.015).abs() < 1e-9,
        "{}",
        controller.loss()
    );
    controller.update(
        start + TICK * 40,
        RateInput {
            owd_us: &[20_000],
            sent_objects: 10,
            ..RateInput::default()
        },
    );
    assert_eq!(controller.loss(), 0.0);
}
