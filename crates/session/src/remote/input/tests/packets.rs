use std::time::Instant;

use coroom_input::inject::{Recorded, RecordingSink};
use coroom_input::{GamepadAxis, InputEvent};
use coroom_transport::proto::input::{InputState, MouseButton};

use super::{kbm, key, packet, texts, worker};
use crate::remote::input::Job;
use crate::{GuestId, Permissions};

#[test]
fn events_lost_past_their_repeats_are_reconciled_from_the_state() {
    let sink = RecordingSink::new();
    let mut worker = worker(&sink);
    let guest = GuestId(1);
    worker.handle(Job::Permissions {
        guest,
        permissions: kbm(),
    });
    let s0 = packet(
        &mut worker,
        guest,
        0,
        &InputState::default(),
        vec![key(30, true)],
    );
    assert_eq!(sink.events_of(guest), vec![key(30, true)]);
    let left = InputEvent::MouseButton {
        button: MouseButton::Left,
        pressed: true,
    };
    let mut s1 = s0.clone();
    for event in [key(30, false), left, InputEvent::MouseMove { dx: 5, dy: 0 }] {
        s1.apply(&event);
    }
    texts(
        &mut worker,
        guest,
        2,
        &s1,
        vec![key(48, true), InputEvent::MouseMove { dx: 2, dy: 0 }],
        3,
    );
    assert_eq!(
        sink.events_of(guest),
        vec![
            key(30, true),
            key(48, true),
            InputEvent::MouseMove { dx: 2, dy: 0 },
            key(30, false),
            left,
            InputEvent::MouseMove { dx: 5, dy: 0 },
        ]
    );
    worker.handle(Job::Packet {
        guest,
        seq: 1,
        received: Instant::now(),
        queued_us: 0,
        network_us: None,
        events: vec![key(30, false)],
        edge_seq: 0,
        state: s1.clone(),
        pads: Vec::new(),
    });
    assert_eq!(
        sink.events_of(guest).len(),
        6,
        "older packets are not applied"
    );
    let s2 = worker.guests[&guest].view.clone();
    packet(&mut worker, guest, 3, &s2, Vec::new());
    assert_eq!(sink.events_of(guest).len(), 6);
    let state = &worker.guests[&guest];
    assert_eq!(state.repaired, 1);
    assert_eq!(state.applied, 6);
    assert_eq!(state.dropped, 1, "the late packet");
    assert_eq!(state.last_seq, Some(3));
    assert_eq!(state.latencies.0.len(), 2);
    assert_eq!(state.queue.p50(), 120);
    assert_eq!(state.network.p50(), 3_000);
    assert_eq!(sink.batch_sizes(), vec![1, 5]);
}

#[test]
fn a_packets_events_are_grouped_per_class() {
    let sink = RecordingSink::new();
    let mut worker = worker(&sink);
    let guest = GuestId(1);
    worker.handle(Job::Permissions {
        guest,
        permissions: Permissions {
            keyboard_mouse: true,
            gamepad_slot: Some(2),
            ..Permissions::VIEW_ONLY
        },
    });
    let axis = |slot, axis, value| InputEvent::GamepadAxis { slot, axis, value };
    let events = vec![
        key(30, true),
        InputEvent::MouseMove { dx: 1, dy: 0 },
        axis(2, GamepadAxis::LeftX, 1000),
        axis(3, GamepadAxis::LeftX, 5),
        axis(2, GamepadAxis::LeftY, -1000),
        InputEvent::ReleaseAll,
        key(30, false),
    ];
    packet(&mut worker, guest, 0, &InputState::default(), events);
    assert_eq!(sink.batch_sizes(), vec![2, 2, 1]);
    let log = sink.log();
    assert_eq!(log[0], Recorded::GamepadAssigned { slot: 2 });
    assert_eq!(log[5], Recorded::ReleaseAll { guest });
    assert_eq!(
        log[6],
        Recorded::Event {
            guest,
            event: key(30, false)
        }
    );
    let state = &worker.guests[&guest];
    assert_eq!(state.applied, 6);
    assert_eq!(state.dropped, 1);
}
