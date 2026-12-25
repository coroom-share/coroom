use std::sync::Arc;

use super::super::{ChatImageFailure, ChatImageState, Shelf};
use super::id;

const READY: ChatImageState = ChatImageState::Ready;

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
    shelf.sending(id(3), Arc::new(vec![0; 10]));
    assert!(shelf.forget_own(id(3)), "one on its way");
    assert_eq!((shelf.state(&id(3)), shelf.get(&id(3))), (None, None));
    assert!(shelf.forget_own(id(1)), "one that failed");
    assert_eq!(shelf.state(&id(1)), None);
    assert!(!shelf.forget_own(id(1)), "nothing left to forget");
    shelf.learn(id(4));
    shelf.next();
    shelf.failed(id(4), failed);
    assert!(!shelf.forget_own(id(4)), "a picture of the chat stays");
    assert_eq!(shelf.state(&id(4)), Some(failed));
}
