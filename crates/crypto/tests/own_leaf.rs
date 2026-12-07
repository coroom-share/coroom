#![allow(clippy::unwrap_used)]

use coroom_crypto::sframe::{MAX_LEAF_INDEX, MEDIA_KEY_LENGTH, MediaError, MediaKey, MediaKeyRing};

fn key(byte: u8) -> MediaKey {
    MediaKey::new([byte; MEDIA_KEY_LENGTH])
}

#[test]
fn an_encryptor_made_before_the_own_leaf_is_known_never_sends_as_another_member() {
    let ring = MediaKeyRing::new();
    let mut encryptor = ring.encryptor();
    assert_eq!(encryptor.encrypt(0, b"x"), Err(MediaError::NoOwnLeaf));
    ring.install_epoch(1, &[(0, key(1)), (1, key(2))]).unwrap();
    assert_eq!(encryptor.epoch(), None);
    assert_eq!(encryptor.encrypt(0, b"x"), Err(MediaError::NoOwnLeaf));

    ring.set_own_leaf(1).unwrap();
    assert_eq!(encryptor.epoch(), Some(1));
    let sealed = encryptor.encrypt(4, b"voice").unwrap();
    let opened = ring.decryptor().decrypt(&sealed).unwrap();
    assert_eq!(opened.sender_leaf, 1);
    assert_eq!(opened.payload, b"voice");
}

#[test]
fn the_own_leaf_is_set_once() {
    let ring = MediaKeyRing::new();
    assert_eq!(ring.own_leaf(), None);
    assert_eq!(
        ring.set_own_leaf(MAX_LEAF_INDEX + 1),
        Err(MediaError::LeafOutOfRange(MAX_LEAF_INDEX + 1))
    );
    ring.set_own_leaf(3).unwrap();
    ring.set_own_leaf(3).unwrap();
    assert_eq!(
        ring.set_own_leaf(0),
        Err(MediaError::OwnLeafSet { own: 3, wanted: 0 })
    );
    assert_eq!(ring.clone().own_leaf(), Some(3));
}
