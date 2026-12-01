use std::time::{Duration, Instant};

use coroom_transport::media::{
    FRAME_PACING_SHARE, PROBE_MAX_PACE_KBPS, PROBE_PACE_GAIN, PROBE_PACKETS, PROBE_TIMEOUT,
    ProbeOutcome, ReceiverCore, probe_pace_kbps,
};
use coroom_transport::proto::control::ControlMessage;
use coroom_transport::proto::media::ObjectHeader;
use coroom_transport::rate::PROBE_START_SHARE;

use crate::packets::probe_datagram;

#[test]
fn a_complete_probe_train_is_reported_and_is_not_media() {
    let mut core = ReceiverCore::new(Duration::from_millis(16));
    let start = Instant::now();
    for index in 0..4u16 {
        let at = start + Duration::from_millis(u64::from(index));
        core.push(&probe_datagram(9, index, 4), at, None);
    }
    assert_eq!(
        core.take_messages(),
        vec![ControlMessage::ProbeResult {
            train: 9,
            sent: 4,
            received: 4,
            bytes: 4 * 1016,
            span_us: 3_000,
        }]
    );
    let outcome = core.last_probe().expect("train reported");
    assert_eq!(outcome.kbps(), Some(8_128));
    assert_eq!(outcome.lost(), 0);
    assert_eq!(core.stats().received_bytes, 0);
    assert_eq!(core.open_group_count(), 0);
    assert_eq!(core.next_timer(), None, "the train is no longer open");
}

#[test]
fn an_incomplete_probe_train_is_reported_on_timeout() {
    let mut core = ReceiverCore::new(Duration::from_millis(16));
    let start = Instant::now();
    core.push(&probe_datagram(3, 0, 4), start, None);
    core.push(
        &probe_datagram(3, 2, 4),
        start + Duration::from_millis(2),
        None,
    );
    assert_eq!(core.next_timer(), Some(start + PROBE_TIMEOUT));
    core.poll(
        start + PROBE_TIMEOUT - Duration::from_millis(1),
        Duration::ZERO,
    );
    assert!(core.take_messages().is_empty(), "not expired yet");
    core.poll(start + PROBE_TIMEOUT, Duration::ZERO);
    let messages = core.take_messages();
    assert_eq!(messages.len(), 1);
    let outcome = core.last_probe().expect("train reported");
    assert_eq!((outcome.received, outcome.sent, outcome.lost()), (2, 4, 2));
    assert_eq!(outcome.kbps(), Some(4_064));
}

#[test]
fn a_probe_with_one_datagram_measures_nothing() {
    let outcome = ProbeOutcome {
        train: 1,
        sent: 48,
        received: 1,
        bytes: 1_200,
        span: Duration::ZERO,
    };
    assert_eq!(outcome.kbps(), None);
    assert_eq!(outcome.lost(), 47);
}

#[test]
fn a_full_probe_train_spans_several_milliseconds() {
    let bytes = usize::from(PROBE_PACKETS) * ObjectHeader::MAX_PACKET;
    let span = bytes as f64 * 8.0 / (f64::from(PROBE_MAX_PACE_KBPS) * 1000.0);
    assert!(span >= 0.005, "{span:.4} s");
}

#[test]
fn probe_trains_leave_at_a_multiple_of_the_cap_up_to_the_ceiling() {
    assert_eq!(probe_pace_kbps(10_000), 100_000);
    assert_eq!(probe_pace_kbps(5_000), 50_000);
    assert_eq!(probe_pace_kbps(50_000), PROBE_MAX_PACE_KBPS);
    assert_eq!(probe_pace_kbps(200_000), PROBE_MAX_PACE_KBPS);
    assert_eq!(probe_pace_kbps(0), PROBE_PACE_GAIN);
    assert_eq!(probe_pace_kbps(u32::MAX), PROBE_MAX_PACE_KBPS);
    let needed = 1.0 / (PROBE_START_SHARE * FRAME_PACING_SHARE / 2.0);
    assert!(f64::from(PROBE_PACE_GAIN) >= needed, "{needed}");
    assert!(f64::from(PROBE_PACE_GAIN) < needed + 1.0, "{needed}");
    let outcome = |kbps: u32| ProbeOutcome {
        train: 1,
        sent: PROBE_PACKETS,
        received: PROBE_PACKETS,
        bytes: 76_800,
        span: Duration::from_secs_f64(75_600.0 * 8.0 / 1000.0 / f64::from(kbps)),
    };
    let pace = Some(probe_pace_kbps(10_000));
    assert_eq!(outcome(110_000).checked_kbps(pace), Some(100_000));
    assert_eq!(outcome(60_000).checked_kbps(pace), Some(60_000));
    assert_eq!(outcome(250_000).checked_kbps(pace), None);
}
