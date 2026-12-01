use std::time::{Duration, Instant};

use super::super::ReceiverCore;
use super::{INTERVAL, packetize, payload};

#[test]
fn an_object_of_an_expired_group_is_late() {
    let mut core = ReceiverCore::new(INTERVAL);
    let now = Instant::now();
    let sources = packetize(0, &payload(5_000, 1), 1184, 0);
    for packet in &sources[1..] {
        core.push(packet, now, None);
    }
    core.poll(now + Duration::from_secs(1), Duration::from_millis(5));
    assert_eq!(core.stats().dropped, 1, "{:?}", core.stats());
    core.push(&sources[0], now + Duration::from_secs(1), None);
    assert_eq!(
        (core.stats().late, core.stats().surplus),
        (1, 0),
        "{:?}",
        core.stats()
    );
}

#[test]
fn repairs_after_a_whole_frame_are_surplus() {
    let mut core = ReceiverCore::new(INTERVAL);
    let now = Instant::now();
    let packets = packetize(0, &payload(5_000, 2), 1184, 3);
    for packet in &packets {
        core.push(packet, now, None);
    }
    assert!(core.pop_frame().is_some());
    assert_eq!(
        (core.stats().late, core.stats().surplus),
        (0, 3),
        "{:?}",
        core.stats()
    );
}
