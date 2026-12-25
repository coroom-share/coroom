use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::{Duration, Instant};

use coroom_transport::crypto::chat::seal_image;
use coroom_transport::proto::blob::BlobRefusal;

use super::super::{
    CHAT_IMAGE_HOST_STORE, CHAT_IMAGE_UPLOAD_EXPIRY, CHAT_IMAGE_UPLOADS_WAITING, Vault,
};
use super::id;

fn bytes(len: usize) -> Arc<Vec<u8>> {
    Arc::new(vec![0u8; len])
}

#[test]
fn an_upload_waits_for_its_message_and_is_served_afterwards() {
    let mut vault = Vault::default();
    let now = Instant::now();
    let sealed = seal_image(b"a picture").expect("seal");
    let body = Arc::new(sealed.sealed.clone());
    assert_eq!(vault.admit(7, sealed.id, now), Ok(()));
    assert!(
        vault.claim(7, sealed.id).is_none(),
        "it has not arrived yet"
    );
    vault.hold(7, sealed.id, Arc::clone(&body), now);
    assert!(vault.sealed(&sealed.id).is_none(), "nobody is served yet");
    assert!(
        vault.claim(8, sealed.id).is_none(),
        "another guest's upload"
    );
    let claimed = vault.claim(7, sealed.id).expect("claimed");
    assert!(vault.claim(7, sealed.id).is_none(), "only once");
    assert!(vault.keep(sealed.id, *sealed.key, claimed).is_empty());
    assert!(vault.has(&sealed.id));
    assert_eq!(vault.sealed(&sealed.id).as_deref(), Some(&*body));
    assert_eq!(vault.open(&sealed.id).as_deref(), Some(&b"a picture"[..]));
    assert_eq!(vault.stored_bytes(), body.len());
}

#[test]
fn a_guest_holds_few_uploads_and_no_identifier_twice() {
    let mut vault = Vault::default();
    let now = Instant::now();
    for n in 0..CHAT_IMAGE_UPLOADS_WAITING as u8 {
        assert_eq!(vault.admit(7, id(n), now), Ok(()));
    }
    assert_eq!(vault.admit(7, id(9), now), Err(BlobRefusal::Full));
    assert_eq!(vault.admit(8, id(0), now), Err(BlobRefusal::Duplicate));
    assert_eq!(vault.admit(8, id(9), now), Ok(()), "each guest has its own");
    vault.hold(7, id(0), bytes(10), now);
    assert_eq!(vault.admit(7, id(10), now), Err(BlobRefusal::Full));
    let claimed = vault.claim(7, id(0)).expect("claimed");
    vault.keep(id(0), [1; 32], claimed);
    assert_eq!(vault.admit(7, id(0), now), Err(BlobRefusal::Duplicate));
    assert_eq!(vault.admit(7, id(10), now), Ok(()));
    vault.abandon(7, id(1));
    assert_eq!(vault.admit(7, id(11), now), Ok(()));
}

#[test]
fn an_upload_without_its_message_expires() {
    let mut vault = Vault::default();
    let start = Instant::now();
    assert_eq!(vault.admit(7, id(1), start), Ok(()));
    assert_eq!(vault.admit(7, id(2), start), Ok(()));
    vault.hold(7, id(1), bytes(10), start);
    let late = start + CHAT_IMAGE_UPLOAD_EXPIRY + Duration::from_secs(1);
    assert_eq!(vault.admit(7, id(3), late), Ok(()), "the held one expired");
    assert!(vault.claim(7, id(1)).is_none());
    assert_eq!(
        vault.admit(7, id(4), late),
        Err(BlobRefusal::Full),
        "one still arriving keeps its place for as long as it arrives"
    );
}

#[test]
fn an_upload_nobody_admitted_is_not_held() {
    let mut vault = Vault::default();
    vault.hold(7, id(1), bytes(10), Instant::now());
    assert!(vault.claim(7, id(1)).is_none());
}

#[test]
fn the_store_drops_the_oldest_first_and_says_which() {
    let mut vault = Vault::default();
    let each = CHAT_IMAGE_HOST_STORE / 4;
    for n in 0..4 {
        assert!(vault.keep(id(n), [n; 32], bytes(each)).is_empty());
    }
    assert_eq!(
        vault.keep(id(4), [4; 32], bytes(each + 1)),
        vec![id(0), id(1)]
    );
    assert!(!vault.has(&id(0)) && !vault.has(&id(1)) && vault.has(&id(2)));
    assert!(vault.stored_bytes() <= CHAT_IMAGE_HOST_STORE);
    assert!(
        vault.keep(id(4), [4; 32], bytes(each)).is_empty(),
        "already kept"
    );
}

#[test]
fn images_leave_with_their_messages_with_the_chat_and_with_the_guest() {
    let mut vault = Vault::default();
    let now = Instant::now();
    for n in 0..3 {
        vault.keep(id(n), [n; 32], bytes(100));
    }
    let kept = BTreeSet::from([id(1), id(2), id(8)]);
    assert_eq!(vault.keep_only(&kept), vec![id(0)]);
    assert!(vault.keep_only(&kept).is_empty());
    assert!(!vault.has(&id(0)) && vault.has(&id(1)) && vault.has(&id(2)));
    assert_eq!(vault.stored_bytes(), 200);
    assert_eq!(vault.admit(7, id(5), now), Ok(()));
    assert_eq!(vault.admit(7, id(6), now), Ok(()));
    vault.hold(7, id(5), bytes(10), now);
    vault.forget_guest(7);
    assert!(vault.claim(7, id(5)).is_none());
    assert_eq!(vault.admit(7, id(5), now), Ok(()));
    assert_eq!(vault.admit(7, id(6), now), Ok(()));
    vault.clear();
    assert!(!vault.has(&id(1)) && vault.sealed(&id(2)).is_none());
    assert_eq!(vault.stored_bytes(), 0);
}
