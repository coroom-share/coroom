use super::*;

#[test]
fn sealed_files_round_trip_and_reject_tampering() {
    let dir = tempfile::tempdir().expect("directory");
    let key = SealKey::derive(&[7u8; 64]).expect("key");
    let file = SealedFile::identity(dir.path(), key.clone());
    assert!(file.load().expect("read").is_none());
    file.save(b"test pkcs8").expect("save");
    let raw = fs::read(file.path()).expect("file");
    assert!(raw.starts_with(MAGIC));
    assert!(
        !raw.windows(5).any(|w| w == b"pkcs8"),
        "no plaintext on disk"
    );
    assert_eq!(
        file.load().expect("read").expect("present").as_slice(),
        b"test pkcs8"
    );
    let other = SealKey::derive(&[8u8; 64]).expect("key");
    assert!(SealedFile::identity(dir.path(), other).load().is_err());
    let relabelled = SealedFile::new(file.path(), "server:other", key.clone());
    assert!(relabelled.load().is_err());
    let mut tampered = raw.clone();
    if let Some(last) = tampered.last_mut() {
        *last ^= 1;
    }
    assert!(key.open("identity", &tampered).is_err());
    assert!(key.open("identity", b"coroom-sealed-1\nxx").is_err());
    assert!(SealKey::derive(b"short").is_err());
    file.delete().expect("delete");
    file.delete().expect("delete twice");
    assert!(file.load().expect("read").is_none());
}

#[test]
fn identities_live_in_sealed_files() {
    let dir = tempfile::tempdir().expect("directory");
    let key = SealKey::derive(&[1u8; 64]).expect("key");
    let store = SealedFile::identity(dir.path(), key.clone());
    let first = crate::Identity::load_or_create(&store).expect("create");
    let again =
        crate::Identity::load_or_create(&SealedFile::identity(dir.path(), key)).expect("read");
    assert_eq!(first.public_key(), again.public_key());
}
