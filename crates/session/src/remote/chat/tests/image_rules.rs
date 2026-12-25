use std::time::Instant;

use coroom_transport::crypto::chat::ChatKind;
use coroom_transport::proto::control::{ChatEntry, ChatImage};

use super::super::image::{CHAT_IMAGE_RATE, CHAT_IMAGE_RATE_WINDOW};
use super::super::wire::Opened;
use super::super::{ChatError, ChatState};
use super::{image, key, pair, sealed_of};

#[test]
fn the_host_counts_the_images_of_each_guest() {
    let (mut host, _) = pair();
    let mut guest = ChatState::default();
    guest.install(key(3), true).expect("key");
    let now = Instant::now();
    for n in 0..=CHAT_IMAGE_RATE as u8 {
        let sealed = sealed_of(
            guest
                .seal_own_with(1, "", Some(image(n, 1000)), now)
                .expect("seal"),
        );
        let accepted = host.accept_from_guest(4, 1, "Carla", &sealed, now);
        if usize::from(n) < CHAT_IMAGE_RATE {
            assert!(accepted.is_ok(), "{n}: {accepted:?}");
        } else {
            assert!(accepted.unwrap_err().contains("too many images"));
        }
    }
    host.forget_guest(4);
    let again = sealed_of(
        guest
            .seal_own_with(1, "", Some(image(40, 1000)), now)
            .expect("seal"),
    );
    let entry = host.open_from_guest(9, 1, "Carla", &again).expect("open");
    let back = host.count_from_guest(9, [4; 32], &entry, now);
    assert!(
        back.unwrap_err().contains("too many images"),
        "who leaves and comes back under another number has the same allowance"
    );
    let later = now + CHAT_IMAGE_RATE_WINDOW;
    assert!(host.count_from_guest(9, [4; 32], &entry, later).is_ok());
    assert!(host.count_from_guest(10, [5; 32], &entry, now).is_ok());
}

#[test]
fn an_identifier_keeps_the_picture_it_came_with() {
    let (mut host, mut guest) = pair();
    let now = Instant::now();
    let mut post = |picture: ChatImage| {
        let entry = ChatEntry {
            guest: 0,
            leaf: 0,
            name: String::new(),
            text: String::new(),
            at_unix_ms: 0,
            image: Some(picture),
        };
        sealed_of(host.post(entry, 0).expect("post").0)
    };
    let first = image(1, 500);
    let other = ChatImage {
        key: [9; 32],
        ..image(1, 500)
    };
    let messages = [post(first.clone()), post(first.clone()), post(other)];
    let mut open = |kind, sealed| guest.open_from_host(kind, sealed, 0, "Ana", now);
    assert!(open(ChatKind::Message, &messages[0]).is_ok());
    let twice = open(ChatKind::Message, &messages[1]);
    assert!(twice.is_ok(), "the same picture again is the same picture");
    let stolen = open(ChatKind::Message, &messages[2]);
    assert!(stolen.unwrap_err().contains("identifier of another"));
    let history = sealed_of(host.history_message(0).expect("history"));
    let Ok(Some(Opened::History(lines))) = open(ChatKind::History, &history) else {
        panic!("expected the history");
    };
    assert_eq!(
        lines.len(),
        2,
        "the line that reuses the identifier is left out"
    );
    assert_eq!(guest.image(&[1; 16]), Some(first), "the first one stays");
}

#[test]
fn an_own_picture_that_comes_back_in_a_history_starts_its_minute() {
    let (mut host, mut guest) = pair();
    let now = Instant::now();
    for n in 0..CHAT_IMAGE_RATE as u8 {
        assert_eq!(guest.hold_own_image(now, [n; 16], 1000), Ok(()));
        let own = guest.seal_own_with(1, "", Some(image(n, 1000)), now);
        let sealed = sealed_of(own.expect("seal"));
        let entry = host.accept_from_guest(7, 1, "Bruno", &sealed, now);
        host.post(entry.expect("accept"), 0).expect("post");
    }
    let history = sealed_of(host.history_message(0).expect("history"));
    let opened = guest.open_from_host(ChatKind::History, &history, 0, "Ana", now);
    assert!(opened.is_ok());
    let wait = Err(ChatError::TooManyImages { wait_secs: 60 });
    assert_eq!(guest.hold_own_image(now, [20; 16], 1000), wait);
    let later = now + CHAT_IMAGE_RATE_WINDOW;
    assert_eq!(guest.hold_own_image(later, [20; 16], 1000), Ok(()));
}

#[test]
fn the_sender_is_told_to_wait_before_too_many_images() {
    let (mut host, mut guest) = pair();
    let now = Instant::now();
    assert_eq!(ChatState::default().can_send(now), Err(ChatError::NoKeys));
    assert_eq!(guest.can_send(now), Ok(()));
    for n in 0..CHAT_IMAGE_RATE as u8 {
        assert_eq!(guest.hold_own_image(now, [n; 16], 1000), Ok(()));
    }
    let wait = Err(ChatError::TooManyImages { wait_secs: 60 });
    let later = now + CHAT_IMAGE_RATE_WINDOW * 2;
    let hold = |guest: &mut ChatState, at| guest.hold_own_image(at, [9; 16], 1000);
    assert_eq!(hold(&mut guest, later), wait, "none has arrived yet");
    let own = guest.seal_own_with(1, "", Some(image(1, 1000)), later);
    let sealed = sealed_of(own.expect("seal"));
    let entry = host.accept_from_guest(7, 1, "Bruno", &sealed, later);
    let (echo, _) = host.post(entry.expect("accept"), 0).expect("post");
    let opened = guest.open_from_host(ChatKind::Message, &sealed_of(echo), 0, "Ana", later);
    assert!(opened.is_ok());
    assert_eq!(hold(&mut guest, later), wait, "its minute starts now");
    guest.settle_own_image(later, &[2; 16], false);
    assert_eq!(hold(&mut guest, later), Ok(()), "one never left");
    let after = later + CHAT_IMAGE_RATE_WINDOW;
    assert_eq!(guest.hold_own_image(after, [10; 16], 1000), Ok(()));
}
