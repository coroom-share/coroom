use std::time::{Duration, Instant};

use coroom_proto::media::{ObjectHeader, Track};

use super::{PROBE_MAX_PACE_KBPS, PROBE_PACKETS, ProbeOutcome, span_for};
use crate::media::{ReceiverCore, datagram};

fn probe_datagram(train: u32, index: u16, count: u16) -> bytes::Bytes {
    let flags = if index + 1 == count {
        ObjectHeader::LAST_OBJECT
    } else {
        0
    };
    let header = ObjectHeader {
        track: Track::Probe,
        flags,
        group: train,
        object: index,
        object_count: count,
        payload_len: 1000,
        epoch_hint: 0,
    };
    datagram(header, &[0u8; 1000])
}

#[test]
fn a_train_drained_in_a_burst_is_rejected_and_a_fast_one_is_clamped() {
    let mut core = ReceiverCore::new(Duration::from_millis(16));
    let start = Instant::now();
    for index in 0..PROBE_PACKETS {
        let at = start + Duration::from_micros(u64::from(index));
        core.push(&probe_datagram(1, index, PROBE_PACKETS), at, None);
    }
    let drained = core.last_probe().expect("train reported");
    let raw = drained.kbps().expect("two or more datagrams");
    assert!(raw > 1_000_000, "{raw} kbit/s");
    assert_eq!(drained.checked_kbps(Some(PROBE_MAX_PACE_KBPS)), None);
    assert_eq!(drained.checked_kbps(None), Some(raw));

    let fast = ProbeOutcome {
        train: 2,
        sent: PROBE_PACKETS,
        received: PROBE_PACKETS,
        bytes: 64 * 1_200,
        span: Duration::from_micros(4_000),
    };
    let fast_raw = fast.kbps().expect("measurable");
    assert!(fast_raw > 100_000 && fast_raw < 200_000, "{fast_raw}");
    assert_eq!(fast.checked_kbps(Some(100_000)), Some(100_000));
    assert_eq!(span_for(fast, 100_000), Duration::from_micros(6_048));

    let slow = ProbeOutcome {
        train: 3,
        sent: PROBE_PACKETS,
        received: PROBE_PACKETS,
        bytes: 64 * 1_200,
        span: Duration::from_micros(30_240),
    };
    assert_eq!(slow.checked_kbps(Some(100_000)), Some(20_000));
    assert_eq!(span_for(slow, 20_000), slow.span);
}
