#![cfg(feature = "pq-sign")]

use coroom_crypto::hybrid::{
    HYBRID_SIGNATURE_LENGTH, HybridPublicKey, HybridSignature, ML_DSA_PUBLIC_KEY_LENGTH,
    verify_hybrid,
};
use coroom_crypto::{Identity, verify_signature};

#[test]
fn the_pq_key_is_derived_deterministically_from_the_identity() {
    let identity = Identity::generate().expect("identity");
    let again =
        Identity::from_pkcs8_der(&identity.to_pkcs8_der().expect("PKCS#8")).expect("reload");
    let a = identity.pq_signing_key().expect("ML-DSA").public_key();
    let b = again.pq_signing_key().expect("ML-DSA").public_key();
    assert_eq!(a, b);
    let other = Identity::generate().expect("other");
    assert_ne!(a, other.pq_signing_key().expect("ML-DSA").public_key());
    assert_eq!(a.len(), ML_DSA_PUBLIC_KEY_LENGTH);
}

#[test]
fn hybrid_signatures_need_both_halves() {
    let identity = Identity::generate().expect("identity");
    let key = identity.hybrid_public_key().expect("hybrid key");
    let key = HybridPublicKey::from_bytes(&key.to_bytes()).expect("round trip");
    let signature = identity.sign_hybrid(b"hello").expect("signature");
    assert_eq!(signature.to_bytes().len(), HYBRID_SIGNATURE_LENGTH);
    let signature = HybridSignature::from_bytes(&signature.to_bytes()).expect("round trip");
    assert!(verify_hybrid(&key, b"hello", &signature).is_ok());
    assert!(verify_hybrid(&key, b"goodbye", &signature).is_err());

    let other = Identity::generate().expect("other");
    let forged = other.sign_hybrid(b"hello").expect("signature");
    let mixed = HybridSignature {
        ed25519: signature.ed25519,
        ml_dsa: forged.ml_dsa.clone(),
    };
    assert!(verify_hybrid(&key, b"hello", &mixed).is_err());
    let mixed = HybridSignature {
        ed25519: forged.ed25519,
        ml_dsa: signature.ml_dsa.clone(),
    };
    assert!(verify_hybrid(&key, b"hello", &mixed).is_err());

    assert!(verify_signature(&key.ed25519, b"hello", &signature.ed25519).is_err());
}

#[test]
fn a_pq_key_not_bound_to_the_identity_is_rejected() {
    let identity = Identity::generate().expect("identity");
    let other = Identity::generate().expect("other");
    let mut key = identity.hybrid_public_key().expect("key");
    key.ml_dsa = other.pq_signing_key().expect("ML-DSA").public_key();
    assert!(HybridPublicKey::from_bytes(&key.to_bytes()).is_err());
    assert!(HybridPublicKey::from_bytes(&[0u8; 10]).is_err());
    assert!(HybridSignature::from_bytes(&[0u8; 10]).is_err());
}
