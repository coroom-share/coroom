use std::time::Instant;

use coroom_transport::crypto::chat::ChatKind;
use coroom_transport::proto::control::{CHAT_HISTORY_MAX, ChatEntry, SealedChat};

use super::super::CHAT_PENDING_MAX;
use super::super::wire::Opened;
use super::{key, pair, sealed_of};

#[test]
fn the_history_keeps_the_last_fifty_and_clears() {
    let (mut host, mut guest) = pair();
    let now = Instant::now();
    for i in 0..CHAT_HISTORY_MAX + 7 {
        let entry = ChatEntry {
            guest: 0,
            leaf: 0,
            name: String::new(),
            text: format!("mensaje {i}"),
            at_unix_ms: i as u64,
            image: None,
        };
        host.post(entry, 0).expect("send");
    }
    let history = host.history();
    assert_eq!(history.len(), CHAT_HISTORY_MAX);
    assert_eq!(history[0].text, "mensaje 7");
    assert_eq!(history[CHAT_HISTORY_MAX - 1].text, "mensaje 56");
    let sealed = sealed_of(host.history_message(0).expect("history"));
    let Some(Opened::History(lines)) = guest
        .open_from_host(ChatKind::History, &sealed, 0, "Ana", now)
        .expect("open")
    else {
        panic!("expected the history");
    };
    assert_eq!(lines.len(), CHAT_HISTORY_MAX);
    assert_eq!(lines[0].text, "mensaje 7");
    assert!(lines.iter().all(|line| line.author.name == "Ana"));
    assert!(
        guest
            .open_from_host(ChatKind::Message, &sealed, 0, "Ana", now)
            .is_err()
    );
    let clear = sealed_of(host.clear(0).expect("clear"));
    assert!(host.history().is_empty());
    assert_eq!(
        guest.open_from_host(ChatKind::Clear, &clear, 0, "Ana", now),
        Ok(Some(Opened::Clear))
    );
    let empty = sealed_of(host.history_message(0).expect("history"));
    assert_eq!(
        guest.open_from_host(ChatKind::History, &empty, 0, "Ana", now),
        Ok(Some(Opened::History(Vec::new())))
    );
}

#[test]
fn messages_of_an_epoch_not_yet_processed_wait_for_it() {
    let (mut host, mut guest) = pair();
    let now = Instant::now();
    host.install(key(4), false).expect("someone joins");
    let entry = ChatEntry {
        guest: 0,
        leaf: 0,
        name: String::new(),
        text: "already in epoch 4".into(),
        at_unix_ms: 9,
        image: None,
    };
    let sealed = sealed_of(host.post(entry, 0).expect("send").0);
    assert_eq!(sealed.epoch, 4);
    assert_eq!(
        guest.open_from_host(ChatKind::Message, &sealed, 0, "Ana", now),
        Ok(None)
    );
    guest.install(key(4), false).expect("commit");
    let opened = guest.flush_pending(0, "Ana", now);
    assert_eq!(opened.len(), 1);
    assert!(matches!(&opened[0], Ok(Opened::Message(line)) if line.text == "already in epoch 4"));
    assert!(guest.flush_pending(0, "Ana", now).is_empty());
    guest.install(key(5), true).expect("someone leaves");
    let old = sealed_of(host.history_message(0).expect("history"));
    assert!(
        guest
            .open_from_host(ChatKind::History, &old, 0, "Ana", now)
            .is_err()
    );
    for _ in 0..CHAT_PENDING_MAX + 5 {
        let future = SealedChat {
            epoch: 9,
            sender_leaf: 0,
            counter: 0,
            ciphertext: vec![0; 32],
        };
        let _ = guest.open_from_host(ChatKind::Message, &future, 0, "Ana", now);
    }
    assert_eq!(guest.pending.len(), CHAT_PENDING_MAX);
}

#[test]
fn after_a_departure_older_epochs_are_refused() {
    let (mut host, mut guest) = pair();
    let now = Instant::now();
    let stale = sealed_of(guest.seal_own(1, "antes de la salida", now).expect("seal"));
    host.install(key(4), true).expect("someone leaves");
    let refused = host
        .accept_from_guest(7, 1, "Bruno", &stale, now)
        .unwrap_err();
    assert!(refused.contains("epoch 3"), "{refused}");
    host.install(key(5), false).expect("someone joins");
    guest
        .install(key(4), true)
        .expect("commit of the departure");
    let previous = sealed_of(guest.seal_own(1, "with epoch 4", now).expect("seal"));
    assert!(
        host.accept_from_guest(7, 1, "Bruno", &previous, now)
            .is_ok()
    );
}
