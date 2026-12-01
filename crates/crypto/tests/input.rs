use coroom_crypto::hpke::PairwiseSecret;
use coroom_crypto::input::{Channel, InputCipher, InputCryptoError, OVERHEAD, Role};

fn pair() -> (InputCipher, InputCipher) {
    let secret = PairwiseSecret::new([7u8; 32]);
    (
        InputCipher::from_pairwise(&secret, Role::Guest).expect("guest"),
        InputCipher::from_pairwise(&secret, Role::Host).expect("host"),
    )
}

#[test]
fn round_trip_on_both_channels() {
    let (mut guest, mut host) = pair();
    assert_eq!(guest.key_id(), host.key_id());
    for channel in [Channel::Stream, Channel::Datagram] {
        for seq in 0..10 {
            let mut sealed = Vec::new();
            guest.seal(channel, seq, b"press W", &mut sealed).unwrap();
            assert_eq!(sealed.len(), b"press W".len() + OVERHEAD);
            let mut out = Vec::new();
            let opened = host.open(&sealed, &mut out).unwrap();
            assert_eq!(opened.channel, channel);
            assert_eq!(opened.seq, seq);
            assert_eq!(opened.plaintext, b"press W");
        }
    }
}

#[test]
fn seal_appends_after_a_prefix() {
    let (mut guest, mut host) = pair();
    let mut datagram = b"header..".to_vec();
    guest
        .seal(Channel::Datagram, 3, b"x", &mut datagram)
        .unwrap();
    let mut out = Vec::new();
    assert_eq!(host.open(&datagram[8..], &mut out).unwrap().plaintext, b"x");
}

#[test]
fn replays_and_old_sequences_are_rejected() {
    let (mut guest, mut host) = pair();
    let mut sealed = Vec::new();
    guest.seal(Channel::Datagram, 5, b"a", &mut sealed).unwrap();
    let mut out = Vec::new();
    host.open(&sealed, &mut out).unwrap();
    assert_eq!(
        host.open(&sealed, &mut out),
        Err(InputCryptoError::Replayed(5))
    );
    let mut late = Vec::new();
    let mut later = Vec::new();
    let mut far = Vec::new();
    let mut guest_b = pair().0;
    guest_b.seal(Channel::Datagram, 2, b"b", &mut late).unwrap();
    guest_b
        .seal(Channel::Datagram, 300, b"c", &mut later)
        .unwrap();
    guest_b
        .seal(Channel::Datagram, 301, b"d", &mut far)
        .unwrap();
    assert!(host.open(&late, &mut out).is_ok());
    assert_eq!(
        host.open(&late, &mut out),
        Err(InputCryptoError::Replayed(2))
    );
    assert!(host.open(&later, &mut out).is_ok());
    assert_eq!(host.open(&late, &mut out), Err(InputCryptoError::TooOld(2)));
    assert!(host.open(&far, &mut out).is_ok());
    let mut stream = Vec::new();
    guest.seal(Channel::Stream, 0, b"e", &mut stream).unwrap();
    assert!(host.open(&stream, &mut out).is_ok());
}

#[test]
fn the_cross_direction_is_rejected() {
    let (mut guest, mut host) = pair();
    let mut sealed = Vec::new();
    guest
        .seal(Channel::Stream, 0, b"hello", &mut sealed)
        .unwrap();
    let mut out = Vec::new();
    assert_eq!(
        guest.open(&sealed, &mut out),
        Err(InputCryptoError::OpenFailed)
    );
    let mut reflected = Vec::new();
    host.seal(Channel::Stream, 0, b"hello", &mut reflected)
        .unwrap();
    assert_eq!(
        host.open(&reflected, &mut out),
        Err(InputCryptoError::OpenFailed)
    );
    assert!(guest.open(&reflected, &mut out).is_ok());
}

#[test]
fn another_secret_or_tampering_is_rejected() {
    let (mut guest, _) = pair();
    let mut other =
        InputCipher::from_pairwise(&PairwiseSecret::new([8u8; 32]), Role::Host).unwrap();
    assert_ne!(other.key_id(), guest.key_id());
    let mut sealed = Vec::new();
    guest
        .seal(Channel::Datagram, 0, b"secret", &mut sealed)
        .unwrap();
    let mut out = Vec::new();
    assert_eq!(
        other.open(&sealed, &mut out),
        Err(InputCryptoError::OpenFailed)
    );
    let (_, mut host) = pair();
    for byte in 0..sealed.len() {
        let mut tampered = sealed.clone();
        tampered[byte] ^= 0x01;
        assert!(host.open(&tampered, &mut out).is_err(), "byte {byte}");
    }
    assert!(host.open(&sealed, &mut out).is_ok());
    assert_eq!(
        host.open(&sealed[..OVERHEAD - 1], &mut out),
        Err(InputCryptoError::Malformed)
    );
}

#[test]
fn sequences_must_grow_when_sealing() {
    let (mut guest, _) = pair();
    let mut out = Vec::new();
    guest.seal(Channel::Stream, 4, b"a", &mut out).unwrap();
    assert_eq!(guest.next_seq(Channel::Stream), 5);
    assert_eq!(guest.next_seq(Channel::Datagram), 0);
    assert_eq!(
        guest.seal(Channel::Stream, 4, b"a", &mut out),
        Err(InputCryptoError::SequenceReused { seq: 4, next: 5 })
    );
    assert!(guest.seal(Channel::Datagram, 0, b"a", &mut out).is_ok());
}
