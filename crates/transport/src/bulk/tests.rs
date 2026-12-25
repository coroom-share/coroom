use super::*;

fn clean(lost_packets: u64) -> PathSample {
    PathSample {
        rtt: Duration::from_millis(30),
        lost_packets,
    }
}

fn run(pacer: &mut BulkPacer, start: Instant, steps: u32, sample: PathSample) -> Instant {
    let mut now = start;
    for _ in 0..steps {
        now += BULK_STEP;
        pacer.observe(now, sample);
    }
    now
}

#[test]
fn the_rate_grows_on_a_clean_path_up_to_the_ceiling() {
    let start = Instant::now();
    let mut pacer = BulkPacer::new(start);
    assert_eq!(pacer.rate_kbps(), BULK_START_KBPS);
    pacer.observe(start, clean(0));
    assert_eq!(pacer.rate_kbps(), 2_500);
    pacer.observe(start + BULK_STEP / 2, clean(0));
    assert_eq!(pacer.rate_kbps(), 2_500, "one step every {BULK_STEP:?}");
    run(&mut pacer, start, 40, clean(0));
    assert_eq!(pacer.rate_kbps(), BULK_CEILING_KBPS);
}

#[test]
fn loss_and_delay_back_the_rate_off_down_to_the_floor() {
    let start = Instant::now();
    let mut pacer = BulkPacer::new(start);
    let now = run(&mut pacer, start, 4, clean(0));
    let before = pacer.rate_kbps();
    pacer.observe(now + BULK_STEP, clean(3));
    let after_loss = pacer.rate_kbps();
    assert!(
        after_loss < before && after_loss > before / 2,
        "{after_loss}"
    );
    let slow = PathSample {
        rtt: Duration::from_millis(30) + BULK_RTT_MARGIN + Duration::from_millis(1),
        lost_packets: 3,
    };
    pacer.observe(now + BULK_STEP * 2, slow);
    assert!(pacer.rate_kbps() < after_loss);
    run(&mut pacer, now + BULK_STEP * 2, 40, slow);
    assert_eq!(pacer.rate_kbps(), BULK_FLOOR_KBPS);
    let barely = PathSample {
        rtt: Duration::from_millis(30) + BULK_RTT_MARGIN,
        lost_packets: 3,
    };
    let mut pacer = BulkPacer::new(start);
    pacer.observe(start, clean(3));
    pacer.observe(start + BULK_STEP, barely);
    assert!(pacer.rate_kbps() > 2_500, "the margin is allowed");
}

#[test]
fn a_path_that_stays_slower_becomes_the_new_base() {
    let start = Instant::now();
    let mut pacer = BulkPacer::new(start);
    pacer.observe(start, clean(0));
    assert_eq!(pacer.base_rtt(), Some(Duration::from_millis(30)));
    let slower = PathSample {
        rtt: Duration::from_millis(90),
        lost_packets: 0,
    };
    let steps = (BULK_BASE_WINDOW.as_millis() / BULK_STEP.as_millis()) as u32;
    let now = run(&mut pacer, start, steps * 2 - 1, slower);
    assert_eq!(pacer.base_rtt(), Some(Duration::from_millis(30)));
    assert_eq!(pacer.rate_kbps(), BULK_FLOOR_KBPS);
    pacer.observe(now + BULK_STEP, slower);
    assert_eq!(pacer.base_rtt(), Some(Duration::from_millis(90)));
    assert!(pacer.rate_kbps() > BULK_FLOOR_KBPS);
}

#[test]
fn the_ceiling_applies_at_once_and_lowers_the_floor_with_it() {
    let start = Instant::now();
    let mut pacer = BulkPacer::new(start);
    pacer.set_ceiling_kbps(800);
    assert_eq!((pacer.rate_kbps(), pacer.ceiling_kbps()), (800, 800));
    run(&mut pacer, start, 10, clean(0));
    assert_eq!(pacer.rate_kbps(), 800);
    pacer.set_ceiling_kbps(200);
    assert_eq!((pacer.rate_kbps(), pacer.floor_kbps()), (200, 200));
    pacer.set_ceiling_kbps(0);
    assert_eq!((pacer.rate_kbps(), pacer.ceiling_kbps()), (1, 1));
    pacer.set_ceiling_kbps(BULK_CEILING_KBPS);
    assert_eq!(pacer.rate_kbps(), BULK_FLOOR_KBPS);
}

#[test]
fn bytes_are_released_at_the_rate_in_small_bursts() {
    let start = Instant::now();
    let mut pacer = BulkPacer::new(start);
    pacer.set_ceiling_kbps(BULK_START_KBPS);
    assert_eq!(pacer.take(start, 1_000_000), 0, "starts without credit");
    assert!(pacer.delay(1_000_000) >= Duration::from_millis(4));
    let burst = (BULK_START_KBPS as usize * 125) * BULK_BURST.as_millis() as usize / 1000;
    let mut total = 0;
    let mut largest = 0;
    for ms in 1..=1000u64 {
        let granted = pacer.take(start + Duration::from_millis(ms), 1_000_000);
        total += granted;
        largest = largest.max(granted);
    }
    let expected = BULK_START_KBPS as usize * 125;
    assert!(total <= expected && total >= expected * 98 / 100, "{total}");
    assert!(largest <= burst, "{largest}");
    let late = start + Duration::from_secs(60);
    assert_eq!(
        pacer.take(late, 1_000_000),
        burst,
        "idle time is not saved up"
    );
}

#[test]
fn the_end_of_a_transfer_is_released_even_if_smaller_than_a_chunk() {
    let start = Instant::now();
    let mut pacer = BulkPacer::new(start);
    assert_eq!(pacer.take(start, 0), 0);
    assert_eq!(pacer.delay(0), Duration::ZERO);
    let soon = start + Duration::from_millis(1);
    assert_eq!(pacer.take(soon, 100), 100);
    assert_eq!(pacer.take(soon, BULK_MIN_CHUNK), 0);
    assert!(pacer.delay(BULK_MIN_CHUNK) >= Duration::from_millis(1));
    assert_eq!(pacer.delay(100), Duration::ZERO);
}
