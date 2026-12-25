use coroom_android::store::SealedStore;
use coroom_session::account::{AccountStorage, Credentials};

pub fn signed_in_store(dir: &std::path::Path) -> SealedStore {
    let store = SealedStore::new(dir, &[5u8; 32]).expect("store");
    store
        .save(&Credentials {
            server: "https://127.0.0.1:9".to_owned(),
            username: "ana".to_owned(),
            display_name: "Ana".to_owned(),
            user_id: 7,
            token: "change-me".to_owned(),
            expires_at: 0,
            trust_fingerprint: None,
            tcp_port: None,
        })
        .expect("save");
    store
}
