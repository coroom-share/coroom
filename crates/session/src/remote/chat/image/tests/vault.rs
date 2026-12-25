use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::{Duration, Instant};

use coroom_transport::crypto::chat::{open_image, seal_image};
use coroom_transport::proto::blob::{BLOB_MAX_LEN, BlobRefusal};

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
    assert_eq!(vault.admit(7, sealed.id, 10, now), Ok(()));
    assert!(
        vault.claim(7, sealed.id, now).is_none(),
        "it has not arrived yet"
    );
    vault.hold(7, sealed.id, Arc::clone(&body), now);
    assert!(vault.sealed(&sealed.id).is_none(), "nobody is served yet");
    assert!(
        vault.claim(8, sealed.id, now).is_none(),
        "another guest's upload"
    );
    let claimed = vault.claim(7, sealed.id, now).expect("claimed");
    assert!(vault.claim(7, sealed.id, now).is_none(), "only once");
    assert!(vault.keep(sealed.id, *sealed.key, claimed).is_empty());
    assert!(vault.has(&sealed.id));
    assert_eq!(vault.sealed(&sealed.id).as_deref(), Some(&*body));
    let stored = vault.locked(&sealed.id).expect("stored");
    let opened = open_image(&stored.key, &sealed.id, &stored.sealed).expect("open");
    assert_eq!(opened, b"a picture");
    assert_eq!(vault.stored_bytes(), body.len());
}

#[test]
fn a_guest_holds_few_uploads_and_no_identifier_twice() {
    let mut vault = Vault::default();
    let now = Instant::now();
    for n in 0..CHAT_IMAGE_UPLOADS_WAITING as u8 {
        assert_eq!(vault.admit(7, id(n), 10, now), Ok(()));
    }
    assert_eq!(vault.admit(7, id(9), 10, now), Err(BlobRefusal::Full));
    assert_eq!(vault.admit(8, id(0), 10, now), Err(BlobRefusal::Duplicate));
    assert_eq!(
        vault.admit(8, id(9), 10, now),
        Ok(()),
        "each guest has its own"
    );
    vault.hold(7, id(0), bytes(10), now);
    assert_eq!(
        vault.admit(7, id(10), 10, now),
        Ok(()),
        "a finished upload nobody claimed gives way to a new one"
    );
    assert!(
        vault.claim(7, id(0), now).is_none(),
        "the one that gave way"
    );
    assert_eq!(vault.admit(7, id(11), 10, now), Err(BlobRefusal::Full));
    vault.hold(7, id(1), bytes(10), now);
    let claimed = vault.claim(7, id(1), now).expect("claimed");
    vault.keep(id(1), [1; 32], claimed);
    assert_eq!(vault.admit(7, id(1), 10, now), Err(BlobRefusal::Duplicate));
    assert_eq!(vault.admit(7, id(11), 10, now), Ok(()));
    vault.abandon(7, id(10));
    assert_eq!(vault.admit(7, id(12), 10, now), Ok(()));
}

#[test]
fn an_upload_says_a_size_within_the_limit() {
    let mut vault = Vault::default();
    let now = Instant::now();
    let too_large = Err(BlobRefusal::TooLarge);
    assert_eq!(vault.admit(7, id(0), 0, now), too_large);
    assert_eq!(vault.admit(7, id(0), BLOB_MAX_LEN + 1, now), too_large);
    assert_eq!(vault.admit(7, id(0), u32::MAX, now), too_large);
    assert_eq!(vault.admit(7, id(0), BLOB_MAX_LEN, now), Ok(()));
    assert_eq!(vault.admit(7, id(1), 1, now), Ok(()));
}

#[test]
fn an_identifier_that_was_posted_is_never_taken_again() {
    let mut vault = Vault::default();
    let now = Instant::now();
    for n in 0..3 {
        vault.keep(id(n), [n; 32], bytes(CHAT_IMAGE_HOST_STORE / 2));
    }
    assert!(!vault.has(&id(0)), "the store let go of the oldest");
    assert_eq!(vault.admit(7, id(0), 10, now), Err(BlobRefusal::Duplicate));
    assert_eq!(vault.keep_only(&BTreeSet::from([id(2)])), vec![id(1)]);
    assert_eq!(vault.admit(7, id(1), 10, now), Err(BlobRefusal::Duplicate));
    assert!(vault.keep(id(1), [9; 32], bytes(10)).is_empty());
    assert!(!vault.has(&id(1)), "nor kept again with another key");
    vault.clear();
    for n in 0..3 {
        let refused = vault.admit(7, id(n), 10, now);
        assert_eq!(refused, Err(BlobRefusal::Duplicate), "{n}");
    }
    assert_eq!(vault.admit(7, id(3), 10, now), Ok(()));
}

#[test]
fn an_upload_without_its_message_expires() {
    let mut vault = Vault::default();
    let start = Instant::now();
    assert_eq!(vault.admit(7, id(1), 10, start), Ok(()));
    assert_eq!(vault.admit(7, id(2), 10, start), Ok(()));
    vault.hold(7, id(1), bytes(10), start);
    let late = start + CHAT_IMAGE_UPLOAD_EXPIRY + Duration::from_secs(1);
    assert_eq!(
        vault.admit(7, id(3), 10, late),
        Ok(()),
        "the held one expired"
    );
    assert!(vault.claim(7, id(1), late).is_none());
    assert_eq!(
        vault.admit(7, id(4), 10, late),
        Err(BlobRefusal::Full),
        "one still arriving keeps its place for as long as it arrives"
    );
}

#[test]
fn an_upload_nobody_admitted_is_not_held() {
    let mut vault = Vault::default();
    let now = Instant::now();
    vault.hold(7, id(1), bytes(10), now);
    assert!(vault.claim(7, id(1), now).is_none());
}

#[test]
fn a_message_that_comes_too_late_finds_no_upload() {
    let mut vault = Vault::default();
    let start = Instant::now();
    for n in [1, 2] {
        assert_eq!(vault.admit(7, id(n), 10, start), Ok(()));
        vault.hold(7, id(n), bytes(10), start);
    }
    let in_time = start + CHAT_IMAGE_UPLOAD_EXPIRY - Duration::from_secs(1);
    assert!(vault.claim(7, id(1), in_time).is_some());
    let late = start + CHAT_IMAGE_UPLOAD_EXPIRY;
    assert!(
        vault.claim(7, id(2), late).is_none(),
        "nobody uploaded since"
    );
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
    assert_eq!(vault.admit(7, id(5), 10, now), Ok(()));
    assert_eq!(vault.admit(7, id(6), 10, now), Ok(()));
    vault.hold(7, id(5), bytes(10), now);
    vault.forget_guest(7);
    assert!(vault.claim(7, id(5), Instant::now()).is_none());
    assert_eq!(vault.admit(7, id(5), 10, now), Ok(()));
    assert_eq!(vault.admit(7, id(6), 10, now), Ok(()));
    vault.clear();
    assert!(!vault.has(&id(1)) && vault.sealed(&id(2)).is_none());
    assert_eq!(vault.stored_bytes(), 0);
}
