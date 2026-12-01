use std::time::{Duration, Instant};

use coroom_transport::media::{MAX_REPAIR_RATIO, ReceiverCore, repair_ratio_for_loss};
use coroom_transport::proto::control::ControlMessage;
use coroom_transport::proto::media::ObjectHeader;

use crate::packets::{INTERVAL, packetize, payload};

#[test]
fn feedback_reports_counters_and_arrivals() {
    let mut core = ReceiverCore::new(INTERVAL);
    let now = Instant::now();
    let sources = packetize(7, &payload(2000, 7));
    for packet in &sources {
        core.push(packet, now, Some(1234));
    }
    let feedback = core.feedback();
    assert_eq!(feedback.highest_group, 7);
    assert_eq!(feedback.owd_samples, vec![(7, 1234)]);
    assert_eq!(
        feedback.received_bytes,
        sources.iter().map(Vec::len).sum::<usize>() as u64
    );
    assert!(core.feedback().owd_samples.is_empty());
}

#[test]
fn garbage_is_counted_and_ignored() {
    let mut core = ReceiverCore::new(INTERVAL);
    let now = Instant::now();
    core.push(&[1, 2, 3], now, None);
    let mut sources = packetize(0, &payload(3000, 9));
    sources[0].truncate(100);
    core.push(&sources[0], now, None);
    assert_eq!(core.stats().invalid, 2);
    assert!(core.pop_frame().is_none());
}

#[test]
fn repair_ratio_is_linear_up_to_five_percent_loss() {
    assert_eq!(repair_ratio_for_loss(0.0), 0.0);
    assert!((repair_ratio_for_loss(0.02) - 0.12).abs() < 1e-9);
    assert_eq!(repair_ratio_for_loss(0.05), MAX_REPAIR_RATIO);
    assert_eq!(repair_ratio_for_loss(0.5), MAX_REPAIR_RATIO);
}

#[test]
fn a_burst_of_lost_groups_requests_a_single_keyframe() {
    let mut core = ReceiverCore::new(INTERVAL);
    let start = Instant::now();
    let rtt = Duration::from_millis(2);
    core.push(&packetize(0, &payload(100, 0))[0], start, None);
    assert!(core.pop_frame().is_some());
    for group in 1..=5 {
        for packet in packetize(group, &payload(3000, group as u8)).iter().skip(1) {
            core.push(packet, start, None);
        }
    }
    core.poll(start + Duration::from_millis(500), rtt);
    let requests: Vec<_> = core
        .take_messages()
        .into_iter()
        .filter(|m| matches!(m, ControlMessage::KeyframeRequest { .. }))
        .collect();
    assert_eq!(requests, vec![ControlMessage::KeyframeRequest { group: 1 }]);
    assert_eq!(core.stats().dropped, 5);

    for packet in packetize(6, &payload(3000, 6)).iter().skip(1) {
        let mut keyframe = packet.clone();
        keyframe[2] |= ObjectHeader::KEYFRAME;
        core.push(&keyframe, start + Duration::from_millis(510), None);
    }
    core.poll(start + Duration::from_millis(560), rtt);
    assert!(
        core.take_messages()
            .contains(&ControlMessage::KeyframeRequest { group: 6 })
    );
}
