#![allow(clippy::unwrap_used)]

use coroom_crypto::Identity;
use coroom_crypto::hpke::{
    HpkeError, PairwiseOffer, RecipientKey, Sealed, accept_pairwise_secret, derive_pairwise_secret,
    open, seal,
};

fn recipients(identity: &Identity) -> Vec<RecipientKey> {
    #[allow(unused_mut)]
    let mut out = vec![RecipientKey::identity(identity.public_key())];
    #[cfg(feature = "pq")]
    out.push(
        RecipientKey::from_signed_pq_key(
            identity.public_key(),
            &coroom_crypto::hpke::signed_pq_key(identity).unwrap(),
        )
        .unwrap(),
    );
    out
}

#[test]
fn seal_and_open() {
    let bob = Identity::generate().unwrap();
    for recipient in recipients(&bob) {
        let sealed = seal(&recipient, b"room key", b"room 1", b"secret").unwrap();
        assert_eq!(sealed.kem, recipient.kem());
        let round = Sealed::from_bytes(&sealed.to_bytes()).unwrap();
        assert_eq!(round, sealed);
        let opened = open(&bob, b"room key", b"room 1", &round).unwrap();
        assert_eq!(opened.as_slice(), b"secret");
    }
}

#[test]
fn opening_with_another_identity_or_context_fails() {
    let bob = Identity::generate().unwrap();
    let eve = Identity::generate().unwrap();
    for recipient in recipients(&bob) {
        let sealed = seal(&recipient, b"info", b"aad", b"secret").unwrap();
        assert_eq!(
            open(&eve, b"info", b"aad", &sealed),
            Err(HpkeError::OpenFailed)
        );
        assert_eq!(
            open(&bob, b"other", b"aad", &sealed),
            Err(HpkeError::OpenFailed)
        );
        assert_eq!(
            open(&bob, b"info", b"other", &sealed),
            Err(HpkeError::OpenFailed)
        );
        let mut tampered = sealed.clone();
        tampered.ciphertext[0] ^= 1;
        assert_eq!(
            open(&bob, b"info", b"aad", &tampered),
            Err(HpkeError::OpenFailed)
        );
    }
    assert!(Sealed::from_bytes(&[0, 0x20, 0xff]).is_err());
    assert_eq!(
        Sealed::from_bytes(&[0x12, 0x34, 0, 0]),
        Err(HpkeError::UnsupportedKem(0x1234))
    );
}

#[test]
fn pairwise_secret_matches_on_both_sides() {
    let guest = Identity::generate().unwrap();
    let host = Identity::generate().unwrap();
    for recipient in recipients(&host) {
        let (offer, guest_secret) = derive_pairwise_secret(&guest, &recipient, b"input").unwrap();
        let offer = PairwiseOffer::from_bytes(&offer.to_bytes()).unwrap();
        let host_secret =
            accept_pairwise_secret(&host, &guest.public_key(), &offer, b"input").unwrap();
        assert_eq!(*guest_secret, *host_secret);

        assert_eq!(
            accept_pairwise_secret(&host, &guest.public_key(), &offer, b"other"),
            Err(HpkeError::BadOfferSignature)
        );
        let impostor = Identity::generate().unwrap();
        assert_eq!(
            accept_pairwise_secret(&host, &impostor.public_key(), &offer, b"input"),
            Err(HpkeError::BadOfferSignature)
        );
        let mut tampered = offer.clone();
        tampered.enc[0] ^= 1;
        assert!(accept_pairwise_secret(&host, &guest.public_key(), &tampered, b"input").is_err());
        let eve = Identity::generate().unwrap();
        if let Ok(secret) = accept_pairwise_secret(&eve, &guest.public_key(), &offer, b"input") {
            assert_ne!(*secret, *guest_secret);
        }
        let (_, again) = derive_pairwise_secret(&guest, &recipient, b"input").unwrap();
        assert_ne!(*again, *guest_secret);
    }
}

#[cfg(feature = "pq")]
#[test]
fn pq_key_must_be_signed_by_its_identity() {
    use coroom_crypto::SIGNATURE_LENGTH;
    use coroom_crypto::hpke::{XWING_PUBLIC_KEY_LENGTH, signed_pq_key};

    let host = Identity::generate().unwrap();
    let other = Identity::generate().unwrap();
    let signed = signed_pq_key(&host).unwrap();
    assert_eq!(signed.len(), XWING_PUBLIC_KEY_LENGTH + SIGNATURE_LENGTH);
    assert_eq!(signed, signed_pq_key(&host).unwrap(), "deterministic");
    assert_eq!(
        RecipientKey::from_signed_pq_key(other.public_key(), &signed),
        Err(HpkeError::BadKeySignature)
    );
    let mut tampered = signed.clone();
    tampered[10] ^= 1;
    assert_eq!(
        RecipientKey::from_signed_pq_key(host.public_key(), &tampered),
        Err(HpkeError::BadKeySignature)
    );
    assert_eq!(
        RecipientKey::from_signed_pq_key(host.public_key(), &signed[1..]),
        Err(HpkeError::Malformed)
    );
}
