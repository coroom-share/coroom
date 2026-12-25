use super::*;

fn clean(lost_packets: u64) -> PathSample {
    PathSample {
        rtt: Duration::from_millis(30),
        lost_packets,
    }
}

fn run(pacer: &mut BulkPacer, start: Instant, steps: u32, sample: PathSample) -> Instant {
    let mut now = start;
    pacer.observe(now, sample);
    for _ in 0..steps * 10 {
        now += BULK_STEP / 10;
        pacer.take(now, usize::MAX);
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
    assert_eq!(pacer.rate_kbps(), BULK_START_KBPS, "nothing sent yet");
    let now = run(&mut pacer, start, 1, clean(0));
    assert_eq!(pacer.rate_kbps(), 1_250);
    let now = now + BULK_STEP / 2;
    pacer.observe(now, clean(0));
    assert_eq!(pacer.rate_kbps(), 1_250, "one step every {BULK_STEP:?}");
    run(&mut pacer, now, 40, clean(0));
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
    run(&mut pacer, start, 2, barely);
    assert!(pacer.rate_kbps() > 1_250, "the margin is allowed");
    let far = |extra| PathSample {
        rtt: Duration::from_millis(200) + extra,
        lost_packets: 0,
    };
    let mut pacer = BulkPacer::new(start);
    let now = run(&mut pacer, start, 4, far(Duration::ZERO));
    let before = pacer.rate_kbps();
    let late = BULK_RTT_MARGIN + Duration::from_millis(1);
    pacer.observe(now + BULK_STEP, far(late));
    assert!(
        pacer.rate_kbps() < before,
        "a long path gets no more margin"
    );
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
    run(&mut pacer, now, 1, slower);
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
    pacer.set_ceiling_kbps(50);
    assert_eq!((pacer.rate_kbps(), pacer.floor_kbps()), (50, 50));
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
    let soon = start + Duration::from_millis(2);
    assert_eq!(pacer.take(soon, 100), 100);
    assert_eq!(pacer.take(soon, BULK_MIN_CHUNK), 0);
    assert!(pacer.delay(BULK_MIN_CHUNK) >= Duration::from_millis(1));
    assert_eq!(pacer.delay(100), Duration::ZERO);
}

#[test]
fn a_pressed_pacer_backs_off_on_a_clean_path() {
    let start = Instant::now();
    let mut pacer = BulkPacer::new(start);
    let now = run(&mut pacer, start, 8, clean(0));
    let before = pacer.rate_kbps();
    pacer.set_pressed(true);
    pacer.observe(now + BULK_STEP, clean(0));
    assert!(pacer.rate_kbps() < before, "{}", pacer.rate_kbps());
    let now = run(&mut pacer, now + BULK_STEP, 40, clean(0));
    assert_eq!(pacer.rate_kbps(), BULK_FLOOR_KBPS);
    pacer.set_pressed(false);
    run(&mut pacer, now, 1, clean(0));
    assert!(pacer.rate_kbps() > BULK_FLOOR_KBPS);
}

#[test]
fn a_rate_nobody_uses_does_not_grow_and_a_rest_goes_back_to_the_start() {
    let start = Instant::now();
    let mut pacer = BulkPacer::new(start);
    let mut now = run(&mut pacer, start, 12, clean(0));
    let reached = pacer.rate_kbps();
    assert!(reached > 10_000, "{reached}");
    for _ in 0..5 {
        now += BULK_STEP;
        pacer.observe(now, clean(0));
    }
    assert_eq!(pacer.rate_kbps(), reached, "nothing was sent at that rate");
    let later = now + BULK_IDLE;
    pacer.observe(later, clean(7));
    assert_eq!(pacer.rate_kbps(), BULK_START_KBPS);
    run(&mut pacer, later, 1, clean(7));
    assert_eq!(
        pacer.rate_kbps(),
        1_250,
        "what was lost meanwhile is not held against it"
    );
    let mut slow = BulkPacer::new(start);
    slow.set_ceiling_kbps(400);
    slow.observe(start + BULK_IDLE, clean(0));
    assert_eq!(slow.rate_kbps(), 400, "a rest never raises the rate");
}
