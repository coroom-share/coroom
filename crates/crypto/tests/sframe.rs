#![allow(clippy::unwrap_used)]

use coroom_crypto::sframe::{
    FrameEncryptor, MAX_OVERHEAD, MEDIA_KEY_LENGTH, MediaError, MediaKey, MediaKeyRing, TAG_LENGTH,
    key_id,
};

fn key(byte: u8) -> MediaKey {
    MediaKey::new([byte; MEDIA_KEY_LENGTH])
}

fn member(leaf: u32) -> MediaKeyRing {
    let ring = MediaKeyRing::new();
    ring.set_own_leaf(leaf).unwrap();
    ring
}

#[test]
fn round_trip_with_three_senders_and_two_overlapping_epochs() {
    let rings: Vec<MediaKeyRing> = (0..3).map(member).collect();
    for ring in &rings {
        ring.install_epoch(7, &[(0, key(1)), (1, key(2)), (2, key(3))])
            .unwrap();
    }
    let mut old: Vec<FrameEncryptor> = rings.iter().map(MediaKeyRing::encryptor).collect();
    let old_frames: Vec<Vec<u8>> = old
        .iter_mut()
        .enumerate()
        .map(|(leaf, enc)| enc.encrypt(leaf as u8, &[leaf as u8; 100]).unwrap())
        .collect();

    for ring in &rings {
        ring.install_epoch(8, &[(0, key(4)), (1, key(5)), (2, key(6))])
            .unwrap();
    }
    let new_frames: Vec<Vec<u8>> = old
        .iter_mut()
        .enumerate()
        .map(|(leaf, enc)| {
            assert_eq!(enc.epoch(), Some(8));
            enc.encrypt(10 + leaf as u8, &[0x80 | leaf as u8; 2000])
                .unwrap()
        })
        .collect();

    let mut decryptor = rings[0].decryptor();
    for (leaf, frame) in old_frames.iter().enumerate() {
        let decrypted = decryptor.decrypt(frame).unwrap();
        assert_eq!(decrypted.sender_leaf, leaf as u32);
        assert_eq!(decrypted.epoch, 7);
        assert_eq!(decrypted.track, leaf as u8);
        assert_eq!(decrypted.payload, vec![leaf as u8; 100]);
    }
    for (leaf, frame) in new_frames.iter().enumerate() {
        let decrypted = decryptor.decrypt(frame).unwrap();
        assert_eq!(decrypted.sender_leaf, leaf as u32);
        assert_eq!(decrypted.epoch, 8);
        assert_eq!(decrypted.track, 10 + leaf as u8);
        assert_eq!(decrypted.payload, vec![0x80 | leaf as u8; 2000]);
    }
}

#[test]
fn tampering_any_byte_fails() {
    let ring = member(0);
    ring.install_epoch(1, &[(0, key(9))]).unwrap();
    let frame = ring.encryptor().encrypt(3, b"secret frame").unwrap();
    for position in 0..frame.len() {
        let mut tampered = frame.clone();
        tampered[position] ^= 0x01;
        assert!(
            ring.decryptor().decrypt(&tampered).is_err(),
            "byte {position}"
        );
    }
    assert!(ring.decryptor().decrypt(&frame[..frame.len() - 1]).is_err());
    assert_eq!(ring.decryptor().decrypt(&[]), Err(MediaError::Malformed));
    assert!(ring.decryptor().decrypt(&frame).is_ok());
}

#[test]
fn replays_are_rejected() {
    let ring = member(0);
    ring.install_epoch(1, &[(0, key(9))]).unwrap();
    let mut encryptor = ring.encryptor();
    let mut decryptor = ring.decryptor();
    let frames: Vec<Vec<u8>> = (0..200)
        .map(|i| encryptor.encrypt(0, &[i as u8; 32]).unwrap())
        .collect();
    assert!(decryptor.decrypt(&frames[0]).is_ok());
    assert!(matches!(
        decryptor.decrypt(&frames[0]),
        Err(MediaError::Replay { counter: 0, .. })
    ));
    assert!(decryptor.decrypt(&frames[150]).is_ok());
    assert!(decryptor.decrypt(&frames[100]).is_ok());
    assert!(decryptor.decrypt(&frames[100]).is_err());
    assert!(matches!(
        decryptor.decrypt(&frames[5]),
        Err(MediaError::Replay { counter: 5, .. })
    ));
    let mut tampered = frames[160].clone();
    let last = tampered.len() - 1;
    tampered[last] ^= 0xff;
    assert_eq!(
        decryptor.decrypt(&tampered),
        Err(MediaError::Authentication)
    );
    assert!(decryptor.decrypt(&frames[160]).is_ok());
}

#[test]
fn rotation_keeps_the_previous_epoch_and_drops_older_ones() {
    let ring = member(1);
    let mut encryptor = ring.encryptor();
    assert_eq!(encryptor.encrypt(0, b"x"), Err(MediaError::NoSendingKey(1)));

    ring.install_epoch(1, &[(0, key(1)), (1, key(2))]).unwrap();
    let first = encryptor.encrypt(0, b"epoch 1").unwrap();
    ring.install_epoch(2, &[(0, key(3)), (1, key(4))]).unwrap();
    let second = encryptor.encrypt(0, b"epoch 2").unwrap();

    let mut decryptor = ring.decryptor();
    ring.install_epoch(3, &[(0, key(5)), (1, key(6))]).unwrap();
    let third = encryptor.encrypt(0, b"epoch 3").unwrap();
    assert_eq!(ring.epochs(), vec![2, 3]);

    assert!(matches!(
        decryptor.decrypt(&first),
        Err(MediaError::UnknownKey(kid)) if kid == key_id(1, 1)
    ));
    assert_eq!(decryptor.decrypt(&second).unwrap().epoch, 2);
    assert_eq!(decryptor.decrypt(&third).unwrap().payload, b"epoch 3");
}

#[test]
fn epochs_must_increase_and_leaves_must_fit() {
    let ring = MediaKeyRing::new();
    ring.install_epoch(5, &[(0, key(1))]).unwrap();
    assert_eq!(
        ring.install_epoch(5, &[(0, key(1))]),
        Err(MediaError::EpochNotNewer {
            epoch: 5,
            newest: 5
        })
    );
    assert_eq!(
        ring.install_epoch(5 + 0x1_0000, &[(0, key(1))]),
        Err(MediaError::EpochCollision(5 + 0x1_0000))
    );
    assert_eq!(
        ring.install_epoch(6, &[(0x1_0000, key(1))]),
        Err(MediaError::LeafOutOfRange(0x1_0000))
    );
    assert_eq!(ring.epochs(), vec![5]);
}

#[test]
fn encryptors_of_the_same_sender_never_reuse_a_counter() {
    let ring = member(0);
    ring.install_epoch(1, &[(0, key(1))]).unwrap();
    let mut a = ring.encryptor();
    let mut b = ring.encryptor();
    let mut out = Vec::new();
    assert_eq!(a.encrypt_into(0, b"1", &mut out).unwrap(), 0);
    assert_eq!(b.encrypt_into(0, b"2", &mut out).unwrap(), 1);
    assert_eq!(a.encrypt_into(0, b"3", &mut out).unwrap(), 2);
}

#[test]
fn buffers_are_reused() {
    let ring = member(0);
    ring.install_epoch(1, &[(0, key(1))]).unwrap();
    let mut encryptor = ring.encryptor();
    let mut decryptor = ring.decryptor();
    let frame = vec![0x5a; 17 * 1024];
    let mut sealed = Vec::with_capacity(frame.len() + MAX_OVERHEAD);
    let mut opened = Vec::with_capacity(frame.len() + TAG_LENGTH);
    let (sealed_ptr, opened_ptr) = (sealed.as_ptr(), opened.as_ptr());
    for _ in 0..10 {
        encryptor.encrypt_into(0, &frame, &mut sealed).unwrap();
        assert!(sealed.len() <= frame.len() + MAX_OVERHEAD);
        let (info, payload) = decryptor.decrypt_into(&sealed, &mut opened).unwrap();
        assert_eq!(info.track, 0);
        assert_eq!(payload, &frame[..]);
    }
    assert_eq!(sealed.as_ptr(), sealed_ptr);
    assert_eq!(opened.as_ptr(), opened_ptr);
}
