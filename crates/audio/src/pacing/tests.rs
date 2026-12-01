use super::*;

fn simulate(
    rate: f64,
    buffer: usize,
    prefill: usize,
    passes: usize,
    missed: &[usize],
    mut decide: impl FnMut(usize, usize) -> usize,
) -> (Vec<usize>, usize, u64, u64) {
    let mut padding = prefill;
    let mut carry = 0.0;
    let (mut underflows, mut max_padding) = (Vec::new(), padding);
    let (mut written, mut consumed) = (prefill as u64, 0u64);
    let mut elapsed = 0;
    for pass in 0..passes {
        carry += rate;
        let whole = carry.floor();
        carry -= whole;
        let wobble = match (pass * 7919) % 3 {
            0 => -1,
            1 => 0,
            _ => 1,
        };
        let want = (whole as i64 + wobble).max(0) as usize;
        elapsed += want;
        if padding < want && pass >= 2 {
            underflows.push(pass);
        }
        let took = want.min(padding);
        padding -= took;
        consumed += took as u64;
        if missed.contains(&pass) {
            continue;
        }
        let frames = decide(padding, elapsed);
        elapsed = 0;
        assert!(
            padding + frames <= buffer,
            "does not fit: {padding} + {frames}"
        );
        padding += frames;
        written += frames as u64;
        max_padding = max_padding.max(padding);
    }
    (underflows, max_padding, written, consumed)
}

const RATES: [f64; 4] = [448.0 * 48_000.0 / 44_100.0, 480.0, 512.0, 960.0];

fn buffer_for(period: usize) -> usize {
    hns_to_frames(500_000).max(2 * period + period / 2)
}

#[test]
fn a_steady_device_settles_at_one_period_and_what_it_wobbles() {
    for rate in RATES {
        let period = rate.ceil() as usize;
        let buffer = buffer_for(period);
        let mut pacing = Pacing::new(buffer, period);
        let prefill = pacing.prefill();
        assert_eq!(
            pacing.target,
            (2 * period).min(buffer),
            "without measurements, it survives a lost event"
        );
        let (underflows, max_padding, written, consumed) =
            simulate(rate, buffer, prefill, 3_000, &[], |padding, elapsed| {
                pacing.frames_to_write(padding, elapsed)
            });
        assert!(underflows.is_empty(), "period {rate}: {underflows:?}");
        assert!(pacing.target <= period + 3, "period {rate}: {pacing:?}");
        assert!(
            max_padding <= 2 * period + 3,
            "period {rate}: {max_padding}"
        );
        let level = written - consumed;
        assert!(
            level <= pacing.target as u64,
            "period {rate}: {written} written, {consumed} consumed"
        );
    }
}

#[test]
fn a_lost_event_is_covered_and_then_measured() {
    for rate in RATES {
        let period = rate.ceil() as usize;
        let buffer = buffer_for(period);
        let mut pacing = Pacing::new(buffer, period);
        let prefill = pacing.prefill();
        let late = MARGIN_WINDOW * 3;
        let missed = [100, late, late + 50];
        let (underflows, ..) = simulate(rate, buffer, prefill, late + 200, &missed, |p, e| {
            pacing.frames_to_write(p, e)
        });
        assert!(
            underflows.len() <= 1 && underflows.iter().all(|&pass| pass > late),
            "period {rate}: {underflows:?}"
        );
        assert!(pacing.margin + 2 >= period, "period {rate}: {pacing:?}");
    }
}

#[test]
fn one_block_per_event_starves_any_period_but_480() {
    let buffer: usize = 480;
    for rate in [448.0 * 48_000.0 / 44_100.0, 512.0] {
        let (underflows, ..) = simulate(rate, 1_100, 0, 1_000, &[], |padding, _| {
            buffer
                .saturating_sub(padding)
                .min(crate::SAMPLES_PER_CHANNEL)
        });
        assert!(
            underflows.len() > 900,
            "period {rate}: {}",
            underflows.len()
        );
    }
}

#[test]
fn the_target_respects_the_buffer_and_unknown_periods() {
    let mut pacing = Pacing::new(4_800, 0);
    assert_eq!(pacing.period, 480);
    assert_eq!(pacing.target, 960);
    assert_eq!(pacing.prefill(), 480);
    assert_eq!(pacing.frames_to_write(480, 0), 480);
    assert_eq!(pacing.frames_to_write(2_000, 0), 0, "never negative");
    let mut small = Pacing::new(1_000, 960);
    assert_eq!(small.target, 1_000, "no more than the buffer");
    assert_eq!(small.frames_to_write(100, 0), 900);
    assert_eq!(hns_to_frames(100_000), 480);
    assert_eq!(hns_to_frames(101_587), 488);
    assert_eq!(hns_to_frames(-5), 0);
}

#[test]
fn an_empty_buffer_counts_the_real_time_that_passed() {
    let mut pacing = Pacing::new(4_800, 480);
    pacing.prefill();
    for _ in 0..MARGIN_WINDOW * 2 {
        let padding = pacing.target - 480;
        pacing.frames_to_write(padding, 480);
    }
    assert_eq!(pacing.margin, 0, "exact device: {pacing:?}");
    let frames = pacing.frames_to_write(0, 1_200);
    assert_eq!(pacing.margin, 1_200 - 480);
    assert_eq!(frames, 480 + 720);
}
