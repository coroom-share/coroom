use super::*;

#[test]
fn extra_delay_moves_the_target() {
    let mut buffer = JitterBuffer::new();
    assert_eq!(buffer.target(), Duration::from_millis(20));
    buffer.set_extra_delay(30);
    assert_eq!(buffer.target(), Duration::from_millis(50));
    assert_eq!(buffer.extra_delay_ms(), 30);
    buffer.set_extra_delay(-500);
    assert_eq!(
        buffer.target(),
        Duration::from_millis(20),
        "never below the margin"
    );
    buffer.jitter_us = 0;
    assert_eq!(buffer.target(), MIN_TARGET);
    buffer.jitter_us = 25_000;
    assert_eq!(buffer.target(), Duration::from_millis(35));
    assert_eq!(buffer.extra_delay_range_ms(), (0, 200));
    buffer.set_extra_delay(20);
    assert_eq!(buffer.target(), Duration::from_millis(55));
}

#[test]
fn av_sync_never_takes_the_target_below_the_jitter() {
    let mut buffer = JitterBuffer::new();
    let (min, _) = buffer.extra_delay_range_ms();
    assert_eq!(min, 0, "there is nothing to remove");
    buffer.set_extra_delay(-200);
    buffer.jitter_us = 0;
    assert_eq!(buffer.target(), MIN_TARGET);
    buffer.jitter_us = 8_000;
    assert_eq!(buffer.target(), Duration::from_millis(18));
    let wobble = |seq: u32| MS * (seq * 7 % 9);
    let (_, stats) = hold(MS, wobble, -50);
    assert!(stats.target_ms >= 18.0, "{stats:?}");
    assert_eq!(stats.concealed + stats.underruns, 0, "{stats:?}");
}

#[test]
fn the_queue_settles_at_the_jitter_not_one_frame_above() {
    let (wait, stats) = hold(3 * MS, |_| Duration::ZERO, 0);
    assert!((wait - 5.0).abs() < 0.5, "{wait} ms {stats:?}");
    assert_eq!((stats.trimmed, stats.stretched), (1, 0), "{stats:?}");
    let (wait, stats) = hold(3 * MS, |_| Duration::ZERO, -10);
    assert!((wait - 5.0).abs() < 0.5, "{wait} ms {stats:?}");
    assert_eq!((stats.trimmed, stats.stretched), (1, 0), "{stats:?}");
    let (wait, stats) = hold(3 * MS, |_| Duration::ZERO, 20);
    assert!((wait - 25.0).abs() < 0.5, "{wait} ms {stats:?}");
    assert!(stats.stretched <= 2 && stats.trimmed <= 1, "{stats:?}");
}

#[test]
fn a_burst_after_a_stall_drains_in_well_under_a_second() {
    let stall = |seq: u32| {
        if (100..106).contains(&seq) {
            FRAME_DURATION * (106 - seq)
        } else {
            Duration::ZERO
        }
    };
    let (wait, stats) = hold(3 * MS, stall, 0);
    assert!((wait - 5.0).abs() < 0.5, "{wait} ms {stats:?}");
    assert_eq!((stats.concealed, stats.late), (2, 2), "{stats:?}");
    assert!(stats.trimmed + stats.late >= 6, "{stats:?}");
    assert!(stats.underruns <= 1, "{stats:?}");
}

#[test]
fn a_two_frame_hiccup_is_concealed_without_growing_the_queue() {
    let late = |seq: u32| if seq == 60 { 25 * MS } else { Duration::ZERO };
    let (wait, stats) = hold(3 * MS, late, 0);
    assert!((wait - 5.0).abs() < 0.5, "{wait} ms {stats:?}");
    assert_eq!((stats.concealed, stats.late), (2, 2), "{stats:?}");
    assert_eq!((stats.trimmed, stats.stretched), (1, 0), "{stats:?}");
    assert_eq!(stats.underruns, 0, "{stats:?}");
}
