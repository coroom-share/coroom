use coroom_input::InputEvent;
use coroom_input::inject::RecordingSink;
use coroom_transport::proto::input::InputState;

use super::{kbm, key, texts, worker};
use crate::remote::input::Job;
use crate::remote::input::state::EdgeOrder;
use crate::{GuestId, Permissions};

fn text(ch: char) -> InputEvent {
    InputEvent::Text { ch }
}

#[test]
fn text_needs_the_keyboard_permission_like_a_key() {
    let sink = RecordingSink::new();
    let mut worker = worker(&sink);
    let guest = GuestId(1);
    worker.handle(Job::Permissions {
        guest,
        permissions: Permissions {
            gamepad_slot: Some(1),
            ..Permissions::VIEW_ONLY
        },
    });
    let s0 = texts(
        &mut worker,
        guest,
        0,
        &InputState::default(),
        vec![text('ñ'), key(30, true)],
        0,
    );
    assert!(
        sink.events_of(guest).is_empty(),
        "nothing arrives without permission"
    );
    assert_eq!(worker.guests[&guest].dropped, 2);
    worker.handle(Job::Permissions {
        guest,
        permissions: kbm(),
    });
    texts(
        &mut worker,
        guest,
        1,
        &s0,
        vec![key(31, true), text('a')],
        2,
    );
    assert_eq!(sink.events_of(guest), vec![key(31, true), text('a')]);
    assert_eq!(sink.batch_sizes().last(), Some(&2), "in the keyboard batch");
}

#[test]
fn texts_are_typed_once_and_in_order_despite_losses_and_repeats() {
    let sink = RecordingSink::new();
    let mut worker = worker(&sink);
    let guest = GuestId(1);
    worker.handle(Job::Permissions {
        guest,
        permissions: kbm(),
    });
    let s0 = texts(
        &mut worker,
        guest,
        0,
        &InputState::default(),
        vec![text('h')],
        0,
    );
    let s2 = texts(
        &mut worker,
        guest,
        2,
        &s0,
        vec![text('h'), key(30, true), text('o'), text('l')],
        0,
    );
    let s3 = texts(&mut worker, guest, 3, &s2, vec![text('o'), text('l')], 2);
    texts(&mut worker, guest, 4, &s3, vec![text('l'), text('a')], 3);
    assert_eq!(
        sink.events_of(guest),
        vec![text('h'), key(30, true), text('o'), text('l'), text('a')]
    );
    assert_eq!(worker.guests[&guest].edges.next, Some(5));
}

#[test]
fn text_order_counts_repeats_and_gives_up_on_texts_no_longer_repeated() {
    let mut order = EdgeOrder::default();
    assert_eq!(order.accept(10, 0), (0, 0), "no texts change nothing");
    assert_eq!(order.next, None);
    assert_eq!(order.accept(10, 2), (0, 0));
    assert_eq!(order.accept(10, 3), (2, 0), "10 and 11 done, 12 new");
    assert_eq!(order.accept(11, 2), (2, 0), "all repeated");
    assert_eq!(order.next, Some(13));
    assert_eq!(order.accept(15, 1), (0, 2));
    assert_eq!(order.next, Some(16));
    let mut order = EdgeOrder {
        next: Some(u16::MAX),
    };
    assert_eq!(order.accept(u16::MAX - 1, 3), (1, 0));
    assert_eq!(order.next, Some(1));
}
