use super::*;
use coroom_session::account::Credentials;

fn credentials(server: &str) -> Credentials {
    Credentials {
        server: server.to_owned(),
        username: "ana".to_owned(),
        display_name: "Ana".to_owned(),
        user_id: 7,
        token: "change-me".to_owned(),
        expires_at: 0,
        trust_fingerprint: None,
        tcp_port: None,
    }
}

#[test]
fn credentials_and_identity_survive_a_restart_and_need_the_same_secret() {
    let dir = tempfile::tempdir().expect("directory");
    let secret = [7u8; 32];
    let store = SealedStore::new(dir.path(), &secret).expect("store");
    let saved = credentials("https://coroom.example.com:4433");
    store.save(&saved).expect("save");
    let (identity, _) = store.load_identity().expect("identity");

    let again = SealedStore::new(dir.path(), &secret).expect("store");
    assert_eq!(
        again.load("https://COROOM.example.com").expect("load"),
        Some(saved)
    );
    assert_eq!(
        again.last_server().as_deref(),
        Some("https://coroom.example.com:4433")
    );
    let (same, _) = again.load_identity().expect("identity");
    assert_eq!(same.public_key(), identity.public_key());

    let other = SealedStore::new(dir.path(), &[8u8; 32]).expect("store");
    assert!(other.load("https://coroom.example.com").is_err());
    assert!(other.load_identity().is_err());
}

#[test]
fn a_short_secret_is_rejected() {
    assert!(SealedStore::new("/nonexistent", &[1u8; 8]).is_err());
}
