use coroom_crypto::chat::{
    CHAT_KEY_LENGTH, ChatCryptoError, ChatKey, ChatKind, ChatRing, Sealed, TAG_LEN, chat_nonce,
};

fn key(epoch: u64, byte: u8) -> ChatKey {
    ChatKey::new(epoch, [byte; CHAT_KEY_LENGTH])
}

#[test]
fn sealed_messages_open_with_the_same_kind_leaf_counter_and_epoch() {
    let key = key(7, 1);
    let sealed = key
        .seal(ChatKind::Message, 3, 9, "hello 👋".as_bytes())
        .expect("seal");
    assert_eq!(sealed.len(), "hello 👋".len() + TAG_LEN);
    assert!(!sealed.windows(4).any(|w| w == b"hell"), "is encrypted");
    assert_eq!(
        key.open(ChatKind::Message, 3, 9, &sealed)
            .expect("opens")
            .as_slice(),
        "hello 👋".as_bytes()
    );
    assert_eq!(
        key.open(ChatKind::History, 3, 9, &sealed),
        Err(ChatCryptoError::Corrupt)
    );
    assert!(key.open(ChatKind::Message, 4, 9, &sealed).is_err());
    assert!(key.open(ChatKind::Message, 3, 10, &sealed).is_err());
    assert!(
        ChatKey::new(8, [1; CHAT_KEY_LENGTH])
            .open(ChatKind::Message, 3, 9, &sealed)
            .is_err(),
        "the epoch is part of the associated data"
    );
    assert!(
        self::key(7, 2)
            .open(ChatKind::Message, 3, 9, &sealed)
            .is_err()
    );
    let mut tampered = sealed.clone();
    tampered[0] ^= 1;
    assert!(key.open(ChatKind::Message, 3, 9, &tampered).is_err());
    assert!(
        key.open(ChatKind::Message, 3, 9, &sealed[..TAG_LEN - 1])
            .is_err()
    );
    assert!(format!("{key:?}").starts_with("ChatKey"));
    assert!(!format!("{key:?}").contains("secret"));
}

#[test]
fn nonces_are_unique_per_sender_and_counter() {
    let mut ring = ChatRing::new();
    assert_eq!(
        ring.seal(ChatKind::Message, 0, b"x").unwrap_err(),
        ChatCryptoError::NoKey
    );
    ring.install(key(1, 1), true).expect("install");
    let mut nonces = std::collections::HashSet::new();
    for leaf in [0, 1, 2] {
        let mut sender = ChatRing::new();
        sender.install(key(1, 1), true).expect("install");
        for _ in 0..100 {
            let sealed = sender.seal(ChatKind::Message, leaf, b"x").expect("seal");
            assert!(nonces.insert(chat_nonce(sealed.sender_leaf, sealed.counter)));
        }
    }
    assert_eq!(nonces.len(), 300);
    let first = ring.seal(ChatKind::Message, 0, b"a").expect("seal");
    let second = ring.seal(ChatKind::Message, 0, b"b").expect("seal");
    assert_eq!((first.counter, second.counter), (0, 1));
    ring.install(key(2, 2), false).expect("install");
    let third = ring.seal(ChatKind::Message, 0, b"c").expect("seal");
    assert_eq!((third.epoch, third.counter), (2, 0));
}

#[test]
fn replays_and_unknown_epochs_are_rejected() {
    let mut sender = ChatRing::new();
    let mut receiver = ChatRing::new();
    sender.install(key(5, 9), true).expect("install");
    receiver.install(key(5, 9), true).expect("install");
    let first = sender.seal(ChatKind::Message, 2, b"one").expect("seal");
    let second = sender.seal(ChatKind::Message, 2, b"two").expect("seal");
    assert_eq!(
        receiver
            .open(ChatKind::Message, &second)
            .expect("opens")
            .as_slice(),
        b"two"
    );
    assert!(matches!(
        receiver.open(ChatKind::Message, &first),
        Err(ChatCryptoError::Replayed { counter: 0, .. })
    ));
    assert!(receiver.open(ChatKind::Message, &second).is_err());
    let third = sender.seal(ChatKind::Message, 2, b"three").expect("seal");
    let mut bad = third.clone();
    bad.ciphertext[0] ^= 0x80;
    assert_eq!(
        receiver.open(ChatKind::Message, &bad),
        Err(ChatCryptoError::Corrupt)
    );
    assert!(receiver.open(ChatKind::Message, &third).is_ok());
    let future = Sealed {
        epoch: 6,
        ..third.clone()
    };
    assert_eq!(
        receiver.open(ChatKind::Message, &future),
        Err(ChatCryptoError::UnknownEpoch(6))
    );
}

#[test]
fn rings_keep_epochs_after_joins_and_forget_them_after_leaves() {
    let mut ring = ChatRing::new();
    ring.install(key(1, 1), true).expect("1");
    assert_eq!(
        ring.install(key(1, 1), false),
        Err(ChatCryptoError::StaleEpoch {
            epoch: 1,
            newest: 1
        })
    );
    for epoch in 2..=6 {
        ring.install(key(epoch, epoch as u8), false).expect("join");
    }
    assert_eq!(ring.epochs(), [3, 4, 5, 6], "at most CHAT_EPOCHS_KEPT");
    ring.install(key(7, 7), true).expect("someone leaves");
    assert_eq!(ring.epochs(), [7]);
    assert_eq!(ring.epoch(), Some(7));
    assert_eq!(ring.newest().map(ChatKey::epoch), Some(7));
}
