use std::time::{Duration, Instant};

use coroom_transport::media::ReceiverCore;
use coroom_transport::proto::control::ControlMessage;
use coroom_transport::proto::media::{ObjectHeader, Track};

use crate::packets::{INTERVAL, datagram, packetize, payload};

#[test]
fn a_lost_tail_is_nacked_after_a_quiet_spell() {
    let mut core = ReceiverCore::new(INTERVAL);
    let start = Instant::now();
    let sources = packetize(2, &payload(6000, 2));
    let rtt = Duration::from_millis(10);
    let last = sources.len() - 1;
    for (i, packet) in sources.iter().take(last).enumerate() {
        let now = start + Duration::from_millis(4 * i as u64);
        core.poll(now, rtt);
        assert!(
            core.take_messages().is_empty(),
            "object {i}: still arriving"
        );
        core.push(packet, now, None);
    }
    let arrived = start + Duration::from_millis(4 * (last as u64 - 1));
    core.poll(arrived + Duration::from_millis(8), rtt);
    assert!(
        core.take_messages().is_empty(),
        "still inside the quiet spell"
    );
    core.poll(arrived + Duration::from_millis(9), rtt);
    assert_eq!(
        core.take_messages(),
        vec![ControlMessage::Nack {
            track: Track::Video,
            group: 2,
            missing: vec![last as u16]
        }]
    );
}

#[test]
fn a_burst_longer_than_the_placeholders_does_not_stall_the_track() {
    let mut core = ReceiverCore::new(INTERVAL);
    let start = Instant::now();
    let rtt = Duration::from_millis(5);
    let at = |group: u32| start + INTERVAL * group;
    for group in 0..3 {
        for packet in &packetize(group, &payload(3000, group as u8)) {
            core.push(packet, at(group), None);
        }
    }
    while core.pop_frame().is_some() {}
    let mut presented = Vec::new();
    for group in 30..90 {
        for packet in &packetize(group, &payload(3000, group as u8)) {
            core.push(packet, at(group), None);
        }
        core.poll(at(group) + INTERVAL / 2, rtt);
        while let Some(frame) = core.pop_frame() {
            presented.push((frame.group, group));
        }
    }
    let first = presented.first().copied().expect("video after the outage");
    assert!(
        first.1 - first.0 <= 4,
        "the first group after the outage is at most 4 frames late: {first:?}"
    );
    assert!(presented.iter().any(|(group, _)| *group == 89));
    assert!(
        core.take_messages()
            .iter()
            .any(|m| matches!(m, ControlMessage::KeyframeRequest { .. })),
        "a keyframe is requested"
    );
    assert_eq!(
        core.stats().invalid,
        0,
        "nothing is rejected for full groups"
    );
}

#[test]
fn paced_groups_are_not_nacked_while_they_keep_arriving() {
    let mut core = ReceiverCore::new(INTERVAL);
    let start = Instant::now();
    let rtt = Duration::from_millis(3);
    for (group, spread, keyframe) in [
        (0u32, INTERVAL.mul_f64(0.8), false),
        (1, INTERVAL * 2, true),
    ] {
        let mut sources = packetize(group, &payload(120_000, group as u8));
        if keyframe {
            for packet in &mut sources {
                let (mut header, body) = ObjectHeader::parse_datagram(packet).expect("header");
                header.flags |= ObjectHeader::KEYFRAME;
                *packet = datagram(header, body);
            }
        }
        let begin = start + INTERVAL * 3 * group;
        let n = sources.len() as u32;
        for (i, packet) in sources.iter().enumerate() {
            let now = begin + spread * i as u32 / n;
            core.poll(now, rtt);
            core.push(packet, now, None);
        }
        core.poll(begin + spread, rtt);
        let frame = core.pop_frame().expect("whole group");
        assert_eq!(frame.group, group);
        assert_eq!(frame.keyframe, keyframe);
    }
    assert_eq!(core.stats().nacks, 0, "{:?}", core.take_messages());
    assert_eq!(core.stats().dropped, 0);
}

#[test]
fn a_nacked_object_that_arrives_completes_the_group() {
    let mut core = ReceiverCore::new(INTERVAL);
    let start = Instant::now();
    let data = payload(5000, 5);
    let sources = packetize(1, &data);
    for packet in sources.iter().skip(1) {
        core.push(packet, start, None);
    }
    core.poll(start + Duration::from_millis(13), Duration::from_millis(10));
    assert_eq!(core.take_messages().len(), 1);
    core.push(&sources[0], start + Duration::from_millis(25), None);
    assert_eq!(core.pop_frame().expect("recovered").payload, data);
    assert_eq!(core.stats().recovered_nack, 1);
}

#[test]
fn whole_lost_groups_are_requested_entirely() {
    let mut core = ReceiverCore::new(INTERVAL);
    let start = Instant::now();
    core.push(&packetize(0, &payload(100, 0))[0], start, None);
    assert_eq!(core.pop_frame().map(|f| f.group), Some(0));
    core.push(&packetize(2, &payload(100, 2))[0], start, None);
    core.poll(start + Duration::from_millis(13), Duration::from_millis(1));
    assert_eq!(
        core.take_messages(),
        vec![ControlMessage::Nack {
            track: Track::Video,
            group: 1,
            missing: vec![]
        }]
    );
    core.poll(start + Duration::from_millis(80), Duration::from_millis(1));
    assert_eq!(core.pop_frame().map(|f| f.group), Some(2));
}
