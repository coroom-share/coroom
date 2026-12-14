use std::time::{Duration, Instant};

use super::*;

fn changed(flow: Flow, role: Role, device: &str) -> DeviceEvent {
    DeviceEvent::DefaultChanged {
        flow,
        role,
        device: Some(device.to_owned()),
    }
}

fn output_on(device: &str) -> Follower {
    Follower::new(Flow::Output, Some(device.to_owned()))
}

#[test]
fn a_new_default_of_the_same_flow_moves_the_stream() {
    let follower = output_on("speakers");
    assert!(follower.moves(&changed(Flow::Output, Role::Console, "headset")));
    assert!(
        !follower.moves(&changed(Flow::Input, Role::Console, "headset")),
        "a new default microphone does not move the output"
    );
    assert!(
        Follower::new(Flow::Input, Some("built-in".to_owned())).moves(&changed(
            Flow::Input,
            Role::Console,
            "usb"
        )),
        "the microphone follows its own default"
    );
}

#[test]
fn only_the_role_the_stream_opened_with_counts() {
    let follower = output_on("speakers");
    assert!(!follower.moves(&changed(Flow::Output, Role::Communications, "headset")));
    assert!(!follower.moves(&changed(Flow::Output, Role::Multimedia, "headset")));
}

#[test]
fn the_device_already_in_use_or_no_device_does_not_move_it() {
    let follower = output_on("speakers");
    assert!(!follower.moves(&changed(Flow::Output, Role::Console, "speakers")));
    assert!(!follower.moves(&DeviceEvent::DefaultChanged {
        flow: Flow::Output,
        role: Role::Console,
        device: None,
    }));
}

#[test]
fn a_lost_device_reopens_on_the_default() {
    let mut follower = output_on("speakers");
    let start = Instant::now();
    follower.note(&DeviceEvent::Invalidated, start);
    assert!(follower.due(start + SETTLE));
}

#[test]
fn a_burst_of_events_reopens_once_after_it_settles() {
    let mut follower = output_on("speakers");
    let start = Instant::now();
    assert!(!follower.due(start), "nothing happened yet");
    follower.note(&changed(Flow::Output, Role::Console, "headset"), start);
    let later = start + SETTLE / 2;
    follower.note(&DeviceEvent::Invalidated, later);
    assert!(!follower.due(start + SETTLE), "the burst is still going");
    assert!(follower.due(later + SETTLE));
    follower.opened(Some("headset".to_owned()));
    assert!(!follower.due(later + SETTLE), "reopened");
    assert!(!follower.moves(&changed(Flow::Output, Role::Console, "headset")));
}

#[test]
fn an_endless_burst_still_reopens() {
    let mut follower = output_on("speakers");
    let start = Instant::now();
    let step = Duration::from_millis(100);
    let mut now = start;
    while now < start + SETTLE_MAX {
        follower.note(&DeviceEvent::Invalidated, now);
        now += step;
    }
    follower.note(&DeviceEvent::Invalidated, now);
    assert!(follower.due(now));
}
