use std::fs;

use coroom_crypto::{
    FileStore, Identity, IdentityError, IdentityStore, KeyringStore, sha256_fingerprint,
    verify_signature,
};

#[test]
fn two_identities_differ() {
    let a = Identity::generate().expect("identity a");
    let b = Identity::generate().expect("identity b");
    assert_ne!(a.public_key(), b.public_key());
    assert_ne!(a.fingerprint(), b.fingerprint());
}

#[test]
fn fingerprint_is_stable_lowercase_hex() {
    let identity = Identity::generate().expect("identity");
    let fingerprint = identity.fingerprint();
    assert_eq!(fingerprint.len(), 64);
    assert!(
        fingerprint
            .chars()
            .all(|c| matches!(c, '0'..='9' | 'a'..='f'))
    );
    assert_eq!(fingerprint, identity.fingerprint());
}

#[test]
fn sha256_fingerprint_matches_known_vector() {
    assert_eq!(
        sha256_fingerprint(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}

#[test]
fn pkcs8_round_trip_keeps_the_identity() {
    let identity = Identity::generate().expect("identity");
    let der = identity.to_pkcs8_der().expect("pkcs8");
    let restored = Identity::from_pkcs8_der(&der).expect("from pkcs8");
    assert_eq!(restored.public_key(), identity.public_key());
    assert!(Identity::from_pkcs8_der(&der[..der.len() / 2]).is_err());
}

#[test]
fn signatures_verify_only_with_the_right_key_and_message() {
    let identity = Identity::generate().expect("identity");
    let other = Identity::generate().expect("other");
    let signature = identity.sign(b"hello");
    assert!(verify_signature(&identity.public_key(), b"hello", &signature).is_ok());
    assert!(verify_signature(&identity.public_key(), b"goodbye", &signature).is_err());
    assert!(verify_signature(&other.public_key(), b"hello", &signature).is_err());
}

#[test]
fn debug_does_not_expose_the_secret_key() {
    let identity = Identity::generate().expect("identity");
    let debug = format!("{identity:?}");
    assert!(debug.contains(&identity.fingerprint()));
    assert!(!debug.contains("signing_key"));
}

#[test]
fn file_store_creates_once_and_reloads_the_same_identity() {
    let dir = tempfile::tempdir().expect("temporary directory");
    let store = FileStore::new(dir.path().join("profile"));
    assert!(store.load().expect("read empty").is_none());

    let created = Identity::load_or_create(&store).expect("create");
    assert!(store.path().exists());
    let loaded = Identity::load_or_create(&store).expect("load");
    assert_eq!(created.public_key(), loaded.public_key());

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(store.path())
            .expect("metadata")
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
    }
}

#[test]
fn file_store_rejects_a_damaged_file() {
    let dir = tempfile::tempdir().expect("temporary directory");
    let store = FileStore::new(dir.path());
    fs::write(store.path(), b"not pkcs8").expect("write");
    let err = Identity::load_or_create(&store).expect_err("must fail");
    assert!(matches!(err, IdentityError::Pkcs8(_)));
}

#[test]
fn keyring_store_round_trip_when_enabled() {
    if std::env::var_os("COROOM_TEST_KEYRING").is_none() || !KeyringStore::is_available() {
        return;
    }
    let store = KeyringStore::with_entry("coroom-test", "identity-test");
    store.delete().expect("clean up");
    let created = Identity::load_or_create(&store).expect("create");
    let loaded = Identity::load_or_create(&store).expect("load");
    assert_eq!(created.public_key(), loaded.public_key());
    store.delete().expect("delete");
}
