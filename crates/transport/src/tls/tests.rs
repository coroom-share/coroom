use super::{Admitted, IdentityKey, spki_from_ed25519_key};
use coroom_crypto::Identity;

#[test]
fn identity_key_builds_from_pkcs8() {
    let identity = Identity::generate().expect("identity");
    let key = IdentityKey::new(&identity).expect("TLS key");
    assert_eq!(key.public_key(), identity.public_key());
    assert_eq!(
        key.certified.cert[0].as_ref(),
        spki_from_ed25519_key(&identity.public_key()).as_slice()
    );
    assert!(!format!("{key:?}").contains("certified"));
}

#[test]
fn admitted_set_tracks_insertions_and_removals() {
    let admitted = Admitted::default();
    let key = [7; 32];
    assert!(!admitted.contains(&key));
    admitted.insert(key);
    assert!(admitted.contains(&key));
    admitted.remove(&key);
    assert!(!admitted.contains(&key));
}
