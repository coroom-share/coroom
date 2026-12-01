use coroom_transport::{ServerTrust, TransportError};

use super::*;

fn avatar_change_error(err: TransportError) -> String {
    avatar_change_text(AvatarChangeError::from(err))
}

fn credentials(server: &str) -> Credentials {
    Credentials {
        server: server.to_owned(),
        username: "ana".to_owned(),
        display_name: "Ana".to_owned(),
        user_id: 2,
        token: "change-me".to_owned(),
        expires_at: 0,
        trust_fingerprint: Some("ab".repeat(32)),
        tcp_port: Some(8443),
    }
}

#[test]
fn credentials_live_per_server_in_the_data_directory() {
    let dir = tempfile::tempdir().expect("temporary directory");
    let store = AccountStore::new(Some(dir.path()), true);
    assert_eq!(store.last_server(), None);
    assert!(store.server(None).is_err());
    let saved = store
        .save(&credentials("https://coroom.example.com:4433"))
        .expect("guardar");
    assert!(saved.ends_with("coroom.example.com.json"), "{saved}");
    assert_eq!(
        store.last_server().as_deref(),
        Some("https://coroom.example.com:4433")
    );
    assert_eq!(
        store.server(None).as_deref(),
        Ok("https://coroom.example.com:4433")
    );
    let loaded = store
        .load("https://coroom.example.com")
        .expect("read")
        .expect("guardadas");
    assert_eq!(loaded, credentials("https://coroom.example.com:4433"));
    assert_eq!(store.load("https://other.example.com").expect("read"), None);
    store.delete("https://coroom.example.com").expect("delete");
    assert_eq!(
        store.load("https://coroom.example.com").expect("read"),
        None
    );
}

#[test]
fn sessions_need_a_login_first() {
    let dir = tempfile::tempdir().expect("temporary directory");
    let options = AccountOptions {
        server: Some("https://coroom.example.com".to_owned()),
        data_dir: Some(dir.path().to_owned()),
        headless: true,
        ..AccountOptions::default()
    };
    let err = session(&options).expect_err("no session");
    assert!(err.contains("coroom login --server"), "{err}");
    AccountStore::new(Some(dir.path()), true)
        .save(&credentials("https://coroom.example.com"))
        .expect("guardar");
    let session = session(&options).expect("session");
    assert!(matches!(session.trust, ServerTrust::Fingerprint(_)));
    assert_eq!(session.credentials.tcp_port, Some(8443));
}

#[test]
fn fingerprints_and_sizes_are_formatted() {
    assert_eq!(
        normalize_fingerprint(&("AB:".repeat(31) + "AB")),
        Ok("ab".repeat(32))
    );
    assert!(normalize_fingerprint("1234").is_err());
    assert_eq!(human_bytes(512), "512 B");
    assert_eq!(human_bytes(1_500_000), "1.5 MB");
    assert_eq!(human_bytes(2_000_000_000), "2.00 GB");
    assert!(!device_name().is_empty());
}

#[test]
fn the_avatar_change_limit_is_explained_in_the_app() {
    let limited = TransportError::Api {
        status: 429,
        code: "too_many_requests".to_owned(),
        message: "demasiadas peticiones seguidas".to_owned(),
    };
    let text = avatar_change_error(limited);
    assert_eq!(text, t!("avatar-too-many-changes"));
    assert!(text.contains("minute"), "{text}");
    let invalid = TransportError::Api {
        status: 400,
        code: "invalid_avatar".to_owned(),
        message: "the avatar must be a PNG image".to_owned(),
    };
    assert_eq!(
        avatar_change_error(invalid),
        "the avatar must be a PNG image"
    );
}

#[test]
fn friend_results_are_sentences_of_their_kind() {
    assert_eq!(
        friend_text(&FriendError::NoSuchUser),
        t!("error-no-such-user")
    );
    assert_eq!(
        friend_text(&FriendError::NoSuchRequest),
        t!("error-no-such-request")
    );
    assert_eq!(
        friend_text(&FriendError::NotFriends),
        t!("error-not-friends")
    );
    assert_eq!(
        friend_text(&FriendError::Account(AccountError::NameTaken)),
        t!("error-name-taken")
    );
    let befriended = friend_change_text(&FriendChange::Befriended("Ana".to_owned()));
    assert!(befriended.contains("Ana"), "{befriended}");
    let requested = friend_change_text(&FriendChange::Requested("Ana".to_owned()));
    assert!(
        requested.contains("Ana") && requested != befriended,
        "{requested}"
    );
    assert_eq!(
        friend_change_text(&FriendChange::Withdrawn),
        t!("home-friend-withdrawn")
    );
    assert_eq!(
        friend_change_text(&FriendChange::Removed),
        t!("home-friend-removed")
    );
}
