use coroom_session::remote::wire::{
    COMMIT, Payload, host_recipient, pairwise_info, require_pq_offer,
};
use coroom_session::transport::crypto::Identity;
use coroom_session::transport::crypto::hpke::{
    HpkeError, Kem, RecipientKey, derive_pairwise_secret, signed_pq_key,
};

#[test]
fn a_tampered_host_key_is_refused_without_falling_back_to_x25519() {
    let host = Identity::generate().expect("host");
    let guest = Identity::generate().expect("guest");
    let signed = signed_pq_key(&host).expect("X-Wing key");
    let recipient = host_recipient(host.public_key(), &signed).expect("good key");
    assert_eq!(recipient.kem(), Kem::XWing);
    let mut tampered = signed.clone();
    tampered[10] ^= 1;
    assert_eq!(
        host_recipient(host.public_key(), &tampered),
        Err(HpkeError::BadKeySignature)
    );
    assert!(host_recipient(host.public_key(), &signed[..100]).is_err());

    let info = pairwise_info("ABC234");
    let (offer, _) = derive_pairwise_secret(&guest, &recipient, &info).expect("offer");
    assert_eq!(require_pq_offer(&offer), Ok(()));
    let (downgraded, _) =
        derive_pairwise_secret(&guest, &RecipientKey::identity(host.public_key()), &info)
            .expect("X25519 offer");
    assert!(require_pq_offer(&downgraded).is_err());
}

#[test]
fn payloads_round_trip() {
    for payload in [
        Payload::Commit(b"c"),
        Payload::Welcome(b"w"),
        Payload::HostPqKey(b"k"),
        Payload::PairwiseOffer(b"o"),
    ] {
        assert_eq!(Payload::decode(&payload.encode()), Some(payload));
    }
}

#[test]
fn unknown_or_empty_payloads_are_rejected() {
    assert_eq!(Payload::decode(&[]), None);
    assert_eq!(Payload::decode(&[COMMIT]), None);
    assert_eq!(Payload::decode(&[0x7f, 1, 2]), None);
    assert_eq!(Payload::decode(&[0x00, 0x01, 0x00]), None);
}

#[test]
fn pairwise_info_depends_on_the_room() {
    assert_ne!(pairwise_info("ABC234"), pairwise_info("ABC235"));
}
