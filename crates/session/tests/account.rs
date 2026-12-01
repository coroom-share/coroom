use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use coroom_session::account::{
    AccountStorage, AvatarChangeError, Credentials, ServerOptions, Zeroizing,
    normalize_fingerprint, server_host, session, trust_for,
};
use coroom_session::transport::crypto::Identity;
use coroom_session::transport::{ServerTrust, TransportError};

#[derive(Default)]
struct MemoryStorage {
    secrets: Mutex<HashMap<String, String>>,
    last: Mutex<Option<String>>,
    identity: OnceLock<Vec<u8>>,
}

impl AccountStorage for MemoryStorage {
    fn load_secret(&self, host: &str) -> Result<Option<Zeroizing<String>>, String> {
        let secrets = self.secrets.lock().map_err(|err| err.to_string())?;
        Ok(secrets.get(host).cloned().map(Zeroizing::new))
    }

    fn save_secret(&self, host: &str, secret: &str) -> Result<String, String> {
        let mut secrets = self.secrets.lock().map_err(|err| err.to_string())?;
        secrets.insert(host.to_owned(), secret.to_owned());
        Ok(format!("memory ({host})"))
    }

    fn delete_secret(&self, host: &str) -> Result<(), String> {
        let mut secrets = self.secrets.lock().map_err(|err| err.to_string())?;
        secrets.remove(host);
        Ok(())
    }

    fn last_server(&self) -> Option<String> {
        self.last.lock().ok().and_then(|last| last.clone())
    }

    fn set_last_server(&self, url: &str) {
        if let Ok(mut last) = self.last.lock() {
            *last = Some(url.to_owned());
        }
    }

    fn load_identity(&self) -> Result<(Identity, String), String> {
        let der = self.identity.get_or_init(|| {
            Identity::generate()
                .and_then(|identity| identity.to_pkcs8_der())
                .expect("new identity")
        });
        let identity = Identity::from_pkcs8_der(der).map_err(|err| err.to_string())?;
        Ok((identity, "memory".to_owned()))
    }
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
fn credentials_live_per_host_in_the_app_storage() {
    let storage = MemoryStorage::default();
    assert_eq!(storage.last_server(), None);
    assert!(storage.server(None).is_err());
    let saved = storage
        .save(&credentials("https://Coroom.example.com:4433"))
        .expect("save");
    assert_eq!(saved, "memory (coroom.example.com)");
    assert_eq!(
        storage.server(None).as_deref(),
        Ok("https://Coroom.example.com:4433")
    );
    assert_eq!(
        storage
            .server(Some(" https://other.example.com/ "))
            .as_deref(),
        Ok("https://other.example.com")
    );
    let loaded = storage
        .load("https://coroom.example.com")
        .expect("read")
        .expect("saved");
    assert_eq!(loaded, credentials("https://Coroom.example.com:4433"));
    assert_eq!(
        storage.load("https://other.example.com").expect("read"),
        None
    );
    storage
        .delete("https://coroom.example.com")
        .expect("delete");
    assert_eq!(
        storage.load("https://coroom.example.com").expect("read"),
        None
    );
}

#[test]
fn damaged_credentials_ask_to_sign_in_again() {
    let storage = MemoryStorage::default();
    storage
        .save_secret("coroom.example.com", "{not json")
        .expect("save");
    let err = storage
        .load("https://coroom.example.com")
        .expect_err("damaged");
    assert!(err.contains("sign in again"), "{err}");
}

#[test]
fn sessions_need_a_login_first() {
    let storage = MemoryStorage::default();
    let options = ServerOptions {
        server: Some("https://coroom.example.com".to_owned()),
        ..ServerOptions::default()
    };
    let err = session(&storage, &options).expect_err("no session");
    assert!(err.contains("coroom login --server"), "{err}");
    storage
        .save(&credentials("https://coroom.example.com"))
        .expect("save");
    let found = session(&storage, &options).expect("session");
    assert!(
        matches!(&found.trust, ServerTrust::Fingerprint(f) if *f == "ab".repeat(32)),
        "{:?}",
        found.trust
    );
    assert_eq!(found.credentials.tcp_port, Some(8443));
    let options = ServerOptions {
        trust_fingerprint: Some("CD:".repeat(31) + "CD"),
        tcp_port: Some(9443),
        ..options
    };
    let found = session(&storage, &options).expect("session");
    assert!(
        matches!(&found.trust, ServerTrust::Fingerprint(f) if *f == "cd".repeat(32)),
        "{:?}",
        found.trust
    );
    assert_eq!(found.credentials.tcp_port, Some(9443));
}

#[test]
fn the_identity_comes_from_the_app_storage() {
    let storage = MemoryStorage::default();
    let (first, place) = storage.load_identity().expect("identity");
    let (again, _) = storage.load_identity().expect("identity");
    assert_eq!(place, "memory");
    assert_eq!(first.fingerprint(), again.fingerprint());
}

#[test]
fn fingerprints_are_normalized() {
    assert_eq!(
        normalize_fingerprint(&("AB:".repeat(31) + "AB")),
        Ok("ab".repeat(32))
    );
    assert!(normalize_fingerprint("1234").is_err());
    assert!(trust_for(Some("1234")).is_err());
    assert_eq!(
        server_host("https://Coroom.Example.com:4433").as_deref(),
        Ok("coroom.example.com")
    );
}

#[test]
fn the_avatar_change_limit_is_told_apart() {
    let limited = TransportError::Api {
        status: 429,
        code: "too_many_requests".to_owned(),
        message: "too many requests in a row".to_owned(),
    };
    assert_eq!(
        AvatarChangeError::from(limited),
        AvatarChangeError::TooManyChanges
    );
    let invalid = TransportError::Api {
        status: 400,
        code: "invalid_avatar".to_owned(),
        message: "the avatar must be a PNG image".to_owned(),
    };
    assert_eq!(
        AvatarChangeError::from(invalid),
        AvatarChangeError::Other("the avatar must be a PNG image".to_owned())
    );
}
