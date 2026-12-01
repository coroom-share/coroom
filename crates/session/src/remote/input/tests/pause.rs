use std::time::Instant;

use coroom_input::inject::{Recorded, RecordingSink};
use coroom_input::{GamepadButton, InputEvent};
use coroom_transport::proto::input::InputState;

use super::{kbm, key, packet, worker};
use crate::remote::input::Job;
use crate::{GuestId, Permissions};

#[test]
fn nothing_is_injected_while_nothing_is_shared() {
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
    worker.core.shared.set_sharing(false);
    worker.housekeeping(Instant::now());
    assert!(worker.paused);
    assert_eq!(sink.log().last(), Some(&Recorded::ReleaseAll { guest }));
    let s1 = packet(&mut worker, guest, 1, &s0, vec![key(48, true)]);
    worker.handle(Job::Paused(false));
    let s2 = packet(&mut worker, guest, 2, &s1, vec![key(48, false)]);
    assert_eq!(sink.events_of(guest), vec![key(30, true)]);
    assert_eq!(worker.guests[&guest].dropped, 2);
    worker.core.shared.set_sharing(true);
    packet(&mut worker, guest, 3, &s2, vec![key(57, true)]);
    assert!(!worker.paused);
    assert_eq!(sink.events_of(guest), vec![key(30, true), key(57, true)]);
    worker.handle(Job::Paused(true));
    worker.core.shared.set_sharing(false);
    worker.core.shared.set_sharing(true);
    worker.housekeeping(Instant::now());
    assert!(worker.paused);
}

fn pads_released(sink: &RecordingSink) -> usize {
    sink.log()
        .iter()
        .filter(|r| matches!(r, Recorded::GamepadReleased { .. }))
        .count()
}

#[test]
fn a_guest_with_the_video_off_injects_nothing_and_keeps_the_pad() {
    let sink = RecordingSink::new();
    let mut worker = worker(&sink);
    let (paused, watching) = (GuestId(1), GuestId(2));
    for (guest, slot) in [(paused, 1), (watching, 2)] {
        worker.handle(Job::Permissions {
            guest,
            permissions: Permissions {
                keyboard_mouse: true,
                gamepad_slot: Some(slot),
                ..Permissions::VIEW_ONLY
            },
        });
    }
    let s0 = packet(
        &mut worker,
        paused,
        0,
        &InputState::default(),
        vec![key(30, true)],
    );
    assert_eq!(sink.events_of(paused), vec![key(30, true)]);
    let pads_before = pads_released(&sink);
    worker.handle(Job::VideoPaused {
        guest: paused,
        paused: true,
    });
    assert_eq!(
        sink.log().last(),
        Some(&Recorded::ReleaseAll { guest: paused })
    );
    let s1 = packet(&mut worker, paused, 1, &s0, vec![key(48, true)]);
    let pad = InputEvent::GamepadButton {
        slot: 1,
        button: GamepadButton::A,
        pressed: true,
    };
    let s2 = packet(&mut worker, paused, 2, &s1, vec![pad]);
    packet(
        &mut worker,
        watching,
        0,
        &InputState::default(),
        vec![key(57, true)],
    );
    assert_eq!(sink.events_of(paused), vec![key(30, true)]);
    assert_eq!(sink.events_of(watching), vec![key(57, true)]);
    assert_eq!(worker.guests[&paused].dropped, 2);
    assert!(!worker.paused, "the pause is only theirs");
    assert_eq!(pads_released(&sink), pads_before);
    worker.handle(Job::VideoPaused {
        guest: paused,
        paused: false,
    });
    packet(&mut worker, paused, 3, &s2, vec![key(44, true)]);
    assert_eq!(sink.events_of(paused), vec![key(30, true), key(44, true)]);
}
