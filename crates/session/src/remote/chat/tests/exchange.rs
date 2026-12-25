use std::time::Instant;

use coroom_transport::crypto::chat::ChatKind;
use coroom_transport::proto::control::ChatEntry;

use super::super::rate::RateLimiter;
use super::super::wire::Opened;
use super::super::{CHAT_RATE_MESSAGES, ChatState, unix_ms_now};
use super::{key, pair, sealed_of};

#[test]
fn the_host_stamps_author_and_time_and_echoes_to_the_author() {
    let (mut host, mut guest) = pair();
    let now = Instant::now();
    let sealed = sealed_of(guest.seal_own(1, "hola", now).expect("seal"));
    assert_eq!(sealed.sender_leaf, 1);
    assert!(!sealed.ciphertext.windows(4).any(|w| w == b"hola"));
    assert!(host.accept_from_guest(7, 2, "Bruno", &sealed, now).is_err());
    let entry = host
        .accept_from_guest(7, 1, "Bruno", &sealed, now)
        .expect("accept");
    assert_eq!(
        (entry.guest, entry.leaf, entry.name.as_str()),
        (7, 1, "Bruno")
    );
    assert!(host.accept_from_guest(7, 1, "Bruno", &sealed, now).is_err());
    let before = unix_ms_now();
    let (echo, entry) = host.post(entry, 0).expect("forward");
    let echo = sealed_of(echo);
    assert!(entry.at_unix_ms >= before);
    assert_eq!(host.history(), std::slice::from_ref(&entry));
    let opened = guest
        .open_from_host(ChatKind::Message, &echo, 0, "Ana", now)
        .expect("open")
        .expect("known epoch");
    let Opened::Message(line) = opened else {
        panic!("expected a message");
    };
    assert!(line.own);
    assert_eq!(line.author.name, "Bruno");
    assert_eq!(line.text, "hola");
    let mine = ChatEntry {
        guest: 0,
        leaf: 0,
        name: String::new(),
        text: "bienvenidos".into(),
        at_unix_ms: 1,
        image: None,
    };
    let (sealed, mine) = host.post(mine, 0).expect("send");
    assert!(mine.at_unix_ms >= entry.at_unix_ms);
    let sealed = sealed_of(sealed);
    let Some(Opened::Message(line)) = guest
        .open_from_host(ChatKind::Message, &sealed, 0, "Ana", now)
        .expect("open")
    else {
        panic!("expected a message");
    };
    assert!(!line.own);
    assert_eq!((line.author.guest, line.author.name.as_str()), (0, "Ana"));
    let forged = sealed_of(guest.seal_own(1, "i am the host", now).expect("seal"));
    assert!(
        guest
            .open_from_host(ChatKind::Message, &forged, 0, "Ana", now)
            .is_err()
    );
}

#[test]
fn the_host_drops_what_exceeds_the_rate() {
    let (mut host, _) = pair();
    let mut guest = ChatState::default();
    guest.install(key(3), true).expect("key");
    let now = Instant::now();
    let mut sealed = Vec::new();
    for i in 0..=CHAT_RATE_MESSAGES {
        guest.own_rate = RateLimiter::default();
        sealed.push(sealed_of(
            guest.seal_own(1, &format!("{i}"), now).expect("seal"),
        ));
    }
    for (i, sealed) in sealed.iter().enumerate() {
        let accepted = host.accept_from_guest(4, 1, "Carla", sealed, now);
        if i < CHAT_RATE_MESSAGES {
            assert!(accepted.is_ok(), "{i}: {accepted:?}");
        } else {
            assert!(accepted.unwrap_err().contains("going too fast"));
        }
    }
    let mut other = ChatState::default();
    other.install(key(3), true).expect("key");
    let theirs = sealed_of(other.seal_own(2, "me too", now).expect("seal"));
    assert!(host.accept_from_guest(5, 2, "Dani", &theirs, now).is_ok());
}
