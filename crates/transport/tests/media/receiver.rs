use std::time::{Duration, Instant};

use coroom_transport::media::{MAX_TRACK_INTERVAL, MIN_TRACK_INTERVAL, ReceiverCore};
use coroom_transport::proto::control::ControlMessage;
use coroom_transport::proto::media::Track;

use crate::packets::{INTERVAL, packetize, payload};

fn nack(group: u32, missing: Vec<u16>) -> Vec<ControlMessage> {
    vec![ControlMessage::Nack {
        track: Track::Video,
        group,
        missing,
    }]
}

#[test]
fn complete_groups_are_delivered_in_order() {
    let mut core = ReceiverCore::new(INTERVAL);
    let now = Instant::now();
    let start = packetize(9, &payload(10, 0));
    let first = packetize(10, &payload(3000, 1));
    let second = packetize(11, &payload(500, 2));
    core.push(&start[0], now, None);
    assert_eq!(core.pop_frame().map(|frame| frame.group), Some(9));
    for packet in &second {
        core.push(packet, now, None);
    }
    assert!(core.pop_frame().is_none(), "11 waits for 10");
    for packet in first.iter().rev() {
        core.push(packet, now, None);
    }
    let a = core.pop_frame().expect("group 10");
    let b = core.pop_frame().expect("group 11");
    assert_eq!((a.group, b.group), (10, 11));
    assert_eq!(a.payload, payload(3000, 1));
    assert_eq!(b.payload, payload(500, 2));
    assert_eq!(core.stats().delivered, 3);
}

#[test]
fn resync_takes_the_next_group_as_the_base() {
    let mut core = ReceiverCore::new(INTERVAL);
    let now = Instant::now();
    for group in 0..5 {
        core.push(&packetize(group, &payload(10, group as u8))[0], now, None);
    }
    core.push(&packetize(6, &payload(10, 6))[0], now, None);
    while core.pop_frame().is_some() {}
    let before = core.stats();
    core.resync(Track::Video);
    assert!(core.pop_frame().is_none(), "pending video is forgotten");
    assert_eq!(
        core.open_group_count(),
        0,
        "neither the hole at 5 nor group 6 stays open"
    );
    core.push(&packetize(600, &payload(10, 7))[0], now, None);
    let frame = core.pop_frame().expect("600 is the new base");
    assert_eq!(frame.group, 600);
    core.poll(now + Duration::from_secs(1), Duration::from_millis(5));
    let after = core.stats();
    assert_eq!(after.lost_objects, before.lost_objects);
    assert_eq!(after.dropped, before.dropped);
    assert_eq!(after.keyframe_requests, before.keyframe_requests);
    assert_eq!(core.open_group_count(), 0);
}

#[test]
fn announced_track_intervals_are_clamped() {
    let mut core = ReceiverCore::new(INTERVAL);
    core.set_track_interval(Track::Video, Duration::from_secs(10));
    assert_eq!(core.track_interval(Track::Video), MAX_TRACK_INTERVAL);
    core.set_track_interval(Track::Video, Duration::ZERO);
    assert_eq!(core.track_interval(Track::Video), MIN_TRACK_INTERVAL);
}

#[test]
fn missing_objects_are_nacked_at_half_deadline_then_dropped() {
    let mut core = ReceiverCore::new(INTERVAL);
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    let sources = packetize(5, &payload(5000, 4));
    for packet in sources.iter().skip(1) {
        core.push(packet, start, None);
    }
    let rtt = Duration::from_millis(10);
    core.poll(at(1), rtt);
    assert!(
        core.take_messages().is_empty(),
        "inside the reordering window"
    );
    core.poll(at(3), rtt);
    assert_eq!(core.take_messages(), nack(5, vec![0]));
    core.poll(at(10), rtt);
    assert!(core.take_messages().is_empty());
    core.poll(at(18), rtt);
    assert_eq!(core.take_messages().len(), 1);
    core.poll(at(30), rtt);
    assert!(core.take_messages().is_empty(), "no third Nack");
    core.poll(at(38), rtt);
    assert_eq!(
        core.take_messages(),
        vec![ControlMessage::KeyframeRequest { group: 5 }]
    );
    assert_eq!(core.stats().dropped, 1);
    assert_eq!(core.stats().nacks, 2);
    assert!(core.next_timer().is_none());
    core.push(&sources[0], at(39), None);
    assert!(core.pop_frame().is_none());
}

#[test]
fn a_hole_at_240_fps_is_nacked_without_panicking() {
    let mut core = ReceiverCore::new(MIN_TRACK_INTERVAL);
    let start = Instant::now();
    let sources = packetize(5, &payload(5000, 4));
    for (index, packet) in sources.iter().enumerate().skip(1) {
        let at = start + Duration::from_micros(100 * index as u64);
        core.push(packet, at, None);
    }
    core.poll(start + Duration::from_millis(3), Duration::from_millis(1));
    assert_eq!(
        core.take_messages(),
        nack(5, vec![0]),
        "the hole is requested before the 4.17 ms interval"
    );
}
