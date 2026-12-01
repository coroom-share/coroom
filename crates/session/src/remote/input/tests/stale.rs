use std::time::{Duration, Instant};

use coroom_input::inject::{Recorded, RecordingSink};
use coroom_transport::proto::input::{InputState, STALE_AFTER};

use super::{kbm, key, packet, worker};
use crate::GuestId;
use crate::remote::input::Job;

#[test]
fn a_silent_guest_is_released_and_then_reconciled() {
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
    let received = Instant::now();
    worker.expire_stale(received + STALE_AFTER / 2);
    assert_eq!(sink.len(), 1);
    worker.expire_stale(received + STALE_AFTER + Duration::from_millis(1));
    assert_eq!(sink.log().last(), Some(&Recorded::ReleaseAll { guest }));
    let state = &worker.guests[&guest];
    assert!(state.stale && !state.view.any_pressed());
    worker.expire_stale(received + STALE_AFTER * 2);
    assert_eq!(sink.len(), 2);
    packet(&mut worker, guest, 1, &s0, Vec::new());
    assert_eq!(sink.events_of(guest), vec![key(30, true), key(30, true)]);
    let state = &worker.guests[&guest];
    assert!(!state.stale && state.view.key_pressed(30));
    assert_eq!(state.repaired, 1);
    let view = state.view.clone();
    let s2 = packet(&mut worker, guest, 2, &view, vec![key(30, false)]);
    assert!(!s2.any_pressed());
    worker.expire_stale(Instant::now() + STALE_AFTER * 3);
    assert_eq!(sink.len(), 4);
    assert!(!worker.guests[&guest].stale);
}

#[test]
fn stats_are_published_on_a_cadence() {
    let sink = RecordingSink::new();
    let mut worker = worker(&sink);
    let guest = GuestId(1);
    worker.handle(Job::Permissions {
        guest,
        permissions: kbm(),
    });
    assert!(worker.guests[&guest].dirty);
    worker.publish(false);
    assert!(
        !worker.guests[&guest].dirty,
        "immediate changes go out without waiting"
    );
    packet(
        &mut worker,
        guest,
        0,
        &InputState::default(),
        vec![key(30, true)],
    );
    assert!(worker.guests[&guest].stats_changed);
    worker.publish(false);
    assert!(
        worker.guests[&guest].stats_changed,
        "samples wait for the periodic publication"
    );
    worker.publish(true);
    assert!(!worker.guests[&guest].stats_changed);
}
