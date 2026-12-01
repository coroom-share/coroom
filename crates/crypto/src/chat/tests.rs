use super::*;
use crate::{Identity, KeyPackageBundle, Processed, RoomGroup};

#[test]
fn a_removed_member_cannot_read_what_is_written_after() {
    let host_identity = Identity::generate().expect("host");
    let mut host = RoomGroup::create(&host_identity).expect("group");
    let mut guests: Vec<RoomGroup> = Vec::new();
    for _ in 0..2 {
        let identity = Identity::generate().expect("guest");
        let (key_package, bundle) = KeyPackageBundle::generate(&identity).expect("KeyPackage");
        let change = host.add_member(&key_package).expect("add");
        for guest in &mut guests {
            guest.process(&change.commit).expect("commit");
        }
        guests.push(
            RoomGroup::join(change.welcome.as_ref().expect("Welcome"), bundle).expect("join"),
        );
    }
    let before = host.chat_key().expect("key");
    assert_eq!(before.epoch(), host.epoch());
    let mut host_ring = ChatRing::new();
    host_ring.install(before.clone(), true).expect("install");
    let mut rings: Vec<ChatRing> = guests
        .iter()
        .map(|group| {
            let mut ring = ChatRing::new();
            ring.install(group.chat_key().expect("key"), true)
                .expect("install");
            ring
        })
        .collect();
    let hello = host_ring
        .seal(ChatKind::Message, host.own_leaf_index(), b"hello to both")
        .expect("seal");
    for ring in &mut rings {
        assert_eq!(
            ring.open(ChatKind::Message, &hello)
                .expect("opens")
                .as_slice(),
            b"hello to both"
        );
    }
    let other = host
        .export_secret("coroom sframe v1", &chat_key_context(host.epoch()), 32)
        .expect("exporter");
    assert_ne!(other.as_slice(), before.secret.as_ref());

    let removed_leaf = guests[1].own_leaf_index();
    let change = host.remove_member(removed_leaf).expect("removal");
    let after = host.chat_key().expect("key");
    assert_eq!(after.epoch(), before.epoch() + 1);
    assert_ne!(after.secret.as_ref(), before.secret.as_ref());
    host_ring.install(after, true).expect("install");
    assert_eq!(host_ring.epochs(), [change.epoch]);
    let secret = host_ring
        .seal(
            ChatKind::Message,
            host.own_leaf_index(),
            b"you no longer read this",
        )
        .expect("seal");

    let processed = guests[0].process(&change.commit).expect("commit");
    assert!(matches!(processed, Processed::Commit { .. }));
    rings[0]
        .install(guests[0].chat_key().expect("key"), true)
        .expect("install");
    assert_eq!(
        rings[0]
            .open(ChatKind::Message, &secret)
            .expect("opens")
            .as_slice(),
        b"you no longer read this"
    );

    assert_eq!(
        guests[1].process(&change.commit).expect("commit"),
        Processed::Removed {
            epoch: change.epoch
        }
    );
    assert!(guests[1].chat_key().is_err());
    assert_eq!(
        rings[1].open(ChatKind::Message, &secret),
        Err(ChatCryptoError::UnknownEpoch(change.epoch))
    );
    assert_eq!(
        before.open(
            ChatKind::Message,
            secret.sender_leaf,
            secret.counter,
            &secret.ciphertext
        ),
        Err(ChatCryptoError::Corrupt)
    );
    let relabelled = ChatKey::new(change.epoch, *before.secret);
    assert!(
        relabelled
            .open(
                ChatKind::Message,
                secret.sender_leaf,
                secret.counter,
                &secret.ciphertext
            )
            .is_err()
    );
}
