use coroom_crypto::credentials::host_file_name;
use coroom_crypto::{CredentialStore, SealKey};

#[test]
fn sealed_credentials_round_trip() {
    let dir = tempfile::tempdir().expect("temporary directory");
    let key = SealKey::derive(&[3u8; 64]).expect("key");
    let store = CredentialStore::sealed(dir.path(), "coroom.example.com", key.clone());
    assert_eq!(store.load().expect("read"), None);
    store.save("{\"token\":\"change-me\"}").expect("save");
    assert_eq!(
        store.load().expect("read").as_deref().map(String::as_str),
        Some("{\"token\":\"change-me\"}")
    );
    assert!(store.describe().contains("Secret portal"));
    let other = CredentialStore::sealed(dir.path(), "other.example.com", key);
    assert_eq!(other.load().expect("read"), None);
    store.delete().expect("delete");
    assert_eq!(store.load().expect("read"), None);
}

#[test]
fn host_names_become_safe_file_names() {
    assert_eq!(host_file_name("coroom.example.com"), "coroom.example.com");
    assert_eq!(host_file_name("::1"), "__1");
    assert_eq!(host_file_name("Coroom.Example.COM"), "coroom.example.com");
    assert_eq!(host_file_name("../.."), ".._..");
    assert_eq!(host_file_name(""), "server");
    assert_eq!(host_file_name(".."), "server");
}

#[test]
fn file_credentials_round_trip_with_owner_only_permissions() {
    let dir = tempfile::tempdir().expect("temporary directory");
    let store = CredentialStore::file(dir.path(), "coroom.example.com");
    assert_eq!(
        store.load().expect("read").as_deref().map(String::as_str),
        None
    );
    store.save("{\"token\":\"change-me\"}").expect("save");
    assert_eq!(
        store.load().expect("read").as_deref().map(String::as_str),
        Some("{\"token\":\"change-me\"}")
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let CredentialStore::File(path) = &store else {
            panic!("expected a file");
        };
        let mode = std::fs::metadata(path)
            .expect("metadata")
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
    }
    store.delete().expect("delete");
    store.delete().expect("deleting twice does not fail");
    assert!(store.load().expect("read").is_none());
}

#[test]
fn keyring_entries_are_per_server() {
    assert_eq!(
        CredentialStore::keyring("Coroom.Example.com"),
        CredentialStore::Keyring {
            service: "coroom".to_owned(),
            user: "server:coroom.example.com".to_owned()
        }
    );
}
