use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Instant;

use coroom_transport::proto::blob::{BLOB_MAX_LEN, BlobRefusal};

use super::super::{CHAT_IMAGE_HOST_STORE, Vault};
use super::id;

fn bytes(len: usize) -> Arc<Vec<u8>> {
    Arc::new(vec![0; len])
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
    assert_eq!(vault.admit(7, id(4), 10, now), Ok(()));
    vault.hold(7, id(4), bytes(10), now);
    assert!(vault.claim(7, id(4), now).is_some());
    let meanwhile = vault.admit(7, id(4), 10, now);
    assert_eq!(
        meanwhile,
        Err(BlobRefusal::Duplicate),
        "claimed, not kept yet"
    );
    assert!(vault.claim(7, id(4), now).is_none());
    vault.clear();
    for n in [0, 1, 2, 4] {
        let refused = vault.admit(7, id(n), 10, now);
        assert_eq!(refused, Err(BlobRefusal::Duplicate), "{n}");
    }
    assert_eq!(vault.admit(7, id(3), 10, now), Ok(()));
}
