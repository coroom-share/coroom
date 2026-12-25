use std::time::Instant;

use coroom_transport::crypto::chat::ChatKind;
use coroom_transport::proto::control::{CHAT_TAG_LEN, ChatImage, ChatImageFormat};

use super::super::image::{CHAT_IMAGE_RATE, ChatImageId};
use super::super::wire::Opened;
use super::super::{ChatError, ChatState};
use super::{key, pair, sealed_of};

fn image(n: u8, bytes: u32) -> ChatImage {
    ChatImage {
        id: [n; 16],
        key: [n ^ 0x55; 32],
        format: ChatImageFormat::Png,
        width: 1280,
        height: 720,
        sealed_len: bytes + CHAT_TAG_LEN as u32,
        preview_width: 16,
        preview_height: 9,
        preview: vec![n; 16 * 9 * 3],
    }
}

#[test]
fn an_image_travels_inside_the_sealed_message_with_its_key() {
    let (mut host, mut guest) = pair();
    let now = Instant::now();
    let sent = image(1, 90_000);
    let sealed = sealed_of(
        guest
            .seal_own_with(1, "", Some(sent.clone()), now)
            .expect("an image needs no text"),
    );
    assert!(!sealed.ciphertext.windows(32).any(|w| w == sent.key));
    let entry = host
        .accept_from_guest(7, 1, "Bruno", &sealed, now)
        .expect("accept");
    assert_eq!(entry.image.as_ref(), Some(&sent));
    assert_eq!(entry.text, "");
    let (echo, entry) = host.post(entry, 0).expect("post");
    assert_eq!(host.image_ids().into_iter().collect::<Vec<_>>(), [[1; 16]]);
    assert_eq!(host.image(&[1; 16]), Some(sent.clone()));
    let opened = guest
        .open_from_host(ChatKind::Message, &sealed_of(echo), 0, "Ana", now)
        .expect("open")
        .expect("known epoch");
    let Opened::Message(line) = opened else {
        panic!("expected a message");
    };
    assert!(line.own);
    let shown = line.image.clone().expect("image");
    assert_eq!(shown.id, ChatImageId([1; 16]));
    assert_eq!(
        (shown.width, shown.height, shown.bytes),
        (1280, 720, 90_000)
    );
    assert_eq!(shown.preview.rgb, sent.preview);
    assert_eq!(guest.image(&[1; 16]), Some(sent), "the key stays inside");
    assert_eq!(
        line.to_string(),
        format!("Bruno: [image PNG 1280x720 88 KB {}]", "01".repeat(16))
    );
    assert_eq!(entry.at_unix_ms, line.at_unix_ms);
}

#[test]
fn text_may_be_empty_only_next_to_an_image() {
    let (mut host, mut guest) = pair();
    let now = Instant::now();
    assert_eq!(guest.seal_own_with(1, "", None, now), Err(ChatError::Empty));
    let captioned = sealed_of(
        guest
            .seal_own_with(1, "look at this", Some(image(2, 1000)), now)
            .expect("seal"),
    );
    let entry = host
        .accept_from_guest(7, 1, "Bruno", &captioned, now)
        .expect("accept");
    assert_eq!(entry.text, "look at this");
}

#[test]
fn the_host_refuses_an_image_out_of_limits() {
    let (mut host, mut guest) = pair();
    let now = Instant::now();
    let mut wide = image(3, 1000);
    wide.width = 9000;
    let mut torn = image(4, 1000);
    torn.preview.pop();
    let mut empty = image(5, 0);
    empty.sealed_len = CHAT_TAG_LEN as u32;
    for (n, wrong) in [wide, torn, empty].into_iter().enumerate() {
        let sealed = sealed_of(guest.seal_own_with(1, "", Some(wrong), now).expect("seal"));
        let refused = host.accept_from_guest(7, 1, "Bruno", &sealed, now);
        assert!(refused.is_err(), "{n}: {refused:?}");
    }
}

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
    assert!(host.accept_from_guest(4, 1, "Carla", &again, now).is_ok());
}

#[test]
fn the_sender_is_told_to_wait_before_too_many_images() {
    let mut guest = ChatState::default();
    let now = Instant::now();
    assert_eq!(guest.can_send(now), Err(ChatError::NoKeys));
    guest.install(key(3), true).expect("key");
    assert_eq!(guest.can_send(now), Ok(()));
    for _ in 0..CHAT_IMAGE_RATE {
        assert_eq!(guest.own_image_rate(now, 1000), Ok(()));
    }
    assert_eq!(
        guest.own_image_rate(now, 1000),
        Err(ChatError::TooManyImages { wait_secs: 60 })
    );
}

#[test]
fn the_history_carries_the_images_and_clearing_forgets_them() {
    let (mut host, mut guest) = pair();
    let now = Instant::now();
    for n in 1..=3 {
        let sealed = sealed_of(
            guest
                .seal_own_with(1, "", Some(image(n, 1000)), now)
                .expect("seal"),
        );
        let entry = host
            .accept_from_guest(7, 1, "Bruno", &sealed, now)
            .expect("accept");
        host.post(entry, 0).expect("post");
    }
    let mut late = ChatState::default();
    late.install(key(3), true).expect("key");
    let history = sealed_of(host.history_message(0).expect("history"));
    let Some(Opened::History(lines)) = late
        .open_from_host(ChatKind::History, &history, 0, "Ana", now)
        .expect("open")
    else {
        panic!("expected the history");
    };
    let ids: Vec<_> = lines
        .iter()
        .filter_map(|line| line.image.as_ref().map(|image| image.id.0[0]))
        .collect();
    assert_eq!(ids, [1, 2, 3]);
    assert!(late.image(&[2; 16]).is_some());
    let clear = sealed_of(host.clear(0).expect("clear"));
    assert!(host.image_ids().is_empty());
    assert_eq!(
        late.open_from_host(ChatKind::Clear, &clear, 0, "Ana", now),
        Ok(Some(Opened::Clear))
    );
    assert!(late.image(&[2; 16]).is_none());
}
