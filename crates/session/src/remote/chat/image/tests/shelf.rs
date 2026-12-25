use std::sync::Arc;

use super::super::{
    CHAT_IMAGE_AUTO_HISTORY, CHAT_IMAGE_STORE, ChatImageFailure, ChatImageState, ImageId, Shelf,
};
use super::id;

const READY: ChatImageState = ChatImageState::Ready;

fn queue(shelf: &mut Shelf) -> Vec<ImageId> {
    let mut queue = Vec::new();
    while let Some(next) = shelf.next() {
        shelf.failed(next, ChatImageState::Gone);
        queue.push(next);
    }
    queue
}

#[test]
fn an_own_image_is_ready_when_its_message_comes_back() {
    let mut shelf = Shelf::default();
    let plain = Arc::new(vec![7u8; 5000]);
    let state = shelf.sending(id(1), Arc::clone(&plain));
    assert_eq!(
        state,
        ChatImageState::Sending {
            sent: 0,
            total: 5000
        }
    );
    assert_eq!(shelf.state(&id(1)), Some(state));
    assert_eq!(
        shelf.get(&id(1)),
        Some(Arc::clone(&plain)),
        "shown while it goes"
    );
    assert_eq!(
        shelf.sent(id(1), 9000),
        Some(ChatImageState::Sending {
            sent: 5000,
            total: 5000
        })
    );
    assert_eq!(shelf.sent(id(2), 10), None);
    assert!(shelf.is_outgoing(&id(1)));
    assert_eq!(shelf.learn(id(1)), vec![(id(1), READY)]);
    assert!(!shelf.is_outgoing(&id(1)));
    assert_eq!(shelf.next(), None, "nothing to download");
    assert_eq!(shelf.state(&id(1)), Some(READY));
    assert_eq!(shelf.get(&id(1)), Some(plain));
}

#[test]
fn an_upload_that_fails_says_so_and_a_cancelled_one_disappears() {
    let mut shelf = Shelf::default();
    shelf.sending(id(1), Arc::new(vec![0; 10]));
    shelf.sending(id(2), Arc::new(vec![0; 10]));
    let failed = ChatImageState::Failed(ChatImageFailure::Send);
    assert_eq!(shelf.drop_outgoing(id(1), true), Some(failed));
    assert_eq!(shelf.state(&id(1)), Some(failed));
    assert_eq!(shelf.get(&id(1)), None);
    assert_eq!(shelf.drop_outgoing(id(2), false), None);
    assert_eq!(shelf.state(&id(2)), None);
    assert_eq!(shelf.drop_outgoing(id(2), true), None, "already gone");
}

#[test]
fn images_of_others_come_one_at_a_time_in_order() {
    let mut shelf = Shelf::default();
    assert!(shelf.learn(id(1)).is_empty());
    assert!(shelf.learn(id(2)).is_empty());
    assert!(shelf.learn(id(1)).is_empty(), "known already");
    assert_eq!(shelf.state(&id(1)), Some(ChatImageState::Waiting));
    assert_eq!(shelf.state(&id(9)), None);
    assert_eq!(shelf.next(), Some(id(1)));
    let fetching = shelf.fetching(id(1), 10, 100);
    assert_eq!(
        fetching,
        ChatImageState::Fetching {
            received: 10,
            total: 100
        }
    );
    assert_eq!(shelf.state(&id(1)), Some(fetching));
    assert!(!shelf.request(id(1)), "it is already coming");
    assert_eq!(shelf.fetched(id(1), vec![1, 2, 3]), vec![(id(1), READY)]);
    assert_eq!(shelf.get(&id(1)).as_deref(), Some(&vec![1, 2, 3]));
    assert!(!shelf.request(id(1)), "it is already here");
    assert_eq!(shelf.learn(id(1)), vec![(id(1), READY)]);
    assert_eq!(shelf.next(), Some(id(2)));
    let failed = ChatImageState::Failed(ChatImageFailure::Fetch);
    assert_eq!(shelf.failed(id(2), failed), vec![(id(2), failed)]);
    assert_eq!(shelf.next(), None);
    assert!(shelf.request(id(2)), "asking again tries again");
    assert_eq!(shelf.state(&id(2)), Some(ChatImageState::Waiting));
    assert_eq!(shelf.next(), Some(id(2)));
}

#[test]
fn the_history_brings_its_newest_images_newest_first() {
    let mut shelf = Shelf::default();
    let ids: Vec<ImageId> = (1..=12).map(id).collect();
    shelf.sending(id(12), Arc::new(vec![0; 10]));
    assert_eq!(shelf.learn_history(&ids), vec![(id(12), READY)]);
    assert!(ids.iter().all(|id| shelf.state(id).is_some()));
    assert!(shelf.request(id(2)), "an old one on request");
    let mut expected = vec![id(2)];
    expected.extend((5..=11).rev().map(id));
    assert_eq!(expected.len(), CHAT_IMAGE_AUTO_HISTORY);
    assert_eq!(queue(&mut shelf), expected);
    assert!(!shelf.request(id(40)), "not an image of this chat");
}

#[test]
fn a_new_history_replaces_what_was_known() {
    let mut shelf = Shelf::default();
    for n in 1..=3 {
        shelf.learn(id(n));
    }
    assert_eq!(shelf.next(), Some(id(1)));
    shelf.fetched(id(1), vec![1; 10]);
    assert_eq!(shelf.next(), Some(id(2)));
    shelf.fetched(id(2), vec![2; 20]);
    shelf.sending(id(9), Arc::new(vec![0; 10]));
    assert_eq!(shelf.learn_history(&[id(2), id(4)]), vec![(id(2), READY)]);
    assert_eq!(shelf.get(&id(1)), None, "no longer part of the chat");
    assert_eq!(shelf.state(&id(1)), None);
    assert_eq!(shelf.state(&id(3)), None);
    assert!(!shelf.request(id(3)));
    assert_eq!(shelf.get(&id(2)).as_deref(), Some(&vec![2; 20]));
    assert!(shelf.is_outgoing(&id(9)), "what is going out stays");
    assert_eq!(queue(&mut shelf), vec![id(4)]);
    assert!(shelf.learn_history(&[]).is_empty());
    assert_eq!(shelf.get(&id(2)), None);
    assert_eq!(shelf.state(&id(4)), None);
}

#[test]
fn an_interrupted_download_goes_back_to_the_front() {
    let mut shelf = Shelf::default();
    shelf.learn(id(1));
    shelf.learn(id(2));
    assert_eq!(shelf.next(), Some(id(1)));
    shelf.fetching(id(1), 50, 100);
    shelf.interrupted();
    assert_eq!(shelf.state(&id(1)), Some(ChatImageState::Waiting));
    assert_eq!(shelf.next(), Some(id(1)));
    shelf.interrupted();
    shelf.interrupted();
    assert_eq!(shelf.next(), Some(id(1)));
    assert_eq!(shelf.next(), Some(id(2)));
}

#[test]
fn clearing_the_chat_forgets_every_image_but_the_ones_going_out() {
    let mut shelf = Shelf::default();
    shelf.learn(id(1));
    shelf.learn(id(2));
    shelf.learn(id(3));
    assert_eq!(shelf.next(), Some(id(1)));
    shelf.fetched(id(1), vec![1]);
    assert_eq!(shelf.next(), Some(id(2)));
    shelf.sending(id(4), Arc::new(vec![0; 10]));
    shelf.clear();
    assert_eq!(shelf.get(&id(1)), None);
    assert_eq!(shelf.state(&id(1)), None);
    assert_eq!(shelf.state(&id(3)), None);
    assert!(
        shelf.fetched(id(2), vec![2]).is_empty(),
        "it arrived too late"
    );
    assert_eq!(shelf.get(&id(2)), None);
    assert_eq!(shelf.state(&id(2)), None);
    assert_eq!(shelf.next(), None);
    assert!(shelf.is_outgoing(&id(4)));
    assert!(matches!(
        shelf.state(&id(4)),
        Some(ChatImageState::Sending { .. })
    ));
}

#[test]
fn a_full_store_lets_go_of_the_oldest_and_says_so() {
    let mut shelf = Shelf::default();
    let each = CHAT_IMAGE_STORE / 4;
    for n in 1..=4 {
        shelf.learn(id(n));
        assert_eq!(shelf.next(), Some(id(n)));
        assert_eq!(shelf.fetched(id(n), vec![0; each]), vec![(id(n), READY)]);
    }
    shelf.learn(id(5));
    assert_eq!(shelf.next(), Some(id(5)));
    assert_eq!(
        shelf.fetched(id(5), vec![0; 1]),
        vec![(id(5), READY), (id(1), ChatImageState::Waiting)]
    );
    assert_eq!(shelf.get(&id(1)), None);
    assert_eq!(shelf.state(&id(1)), Some(ChatImageState::Waiting));
    assert!(shelf.request(id(1)), "it can be brought again");
}
