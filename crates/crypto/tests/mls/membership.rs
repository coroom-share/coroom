use coroom_crypto::Identity;
use coroom_crypto::mls::{KeyPackageBundle, MlsError, Processed};

use super::{exporter, room};

#[test]
fn host_and_three_guests_share_epoch_and_exporter() {
    let (host_identity, host, guests) = room(3);
    assert_eq!(host.epoch(), 3);
    assert_eq!(host.members().len(), 4);
    assert_eq!(host.members()[0].public_key, host_identity.public_key());
    for guest in &guests {
        let group = guest.group.as_ref().unwrap();
        assert_eq!(group.epoch(), host.epoch());
        assert_eq!(exporter(group), exporter(&host));
        assert_eq!(group.members(), host.members());
        assert_eq!(group.host_leaf_index(), host.own_leaf_index());
        assert!(
            group
                .members()
                .iter()
                .any(|m| m.public_key == guest.identity.public_key())
        );
    }
    let keys = host.media_keys().unwrap();
    assert_eq!(keys.len(), 4);
    assert_ne!(*keys[0].1, *keys[1].1);
    for guest in &guests {
        let theirs = guest.group.as_ref().unwrap().media_keys().unwrap();
        assert_eq!(theirs.len(), keys.len());
        for ((a_leaf, a_key), (b_leaf, b_key)) in keys.iter().zip(theirs.iter()) {
            assert_eq!(a_leaf, b_leaf);
            assert_eq!(**a_key, **b_key);
        }
    }
}

#[test]
fn removed_guest_cannot_derive_the_new_exporter() {
    let (_host_identity, mut host, mut guests) = room(3);
    let old = exporter(&host);
    let removed_leaf = guests[1].group.as_ref().unwrap().own_leaf_index();
    let change = host.remove_member(removed_leaf).unwrap();
    assert!(change.welcome.is_none());
    assert_eq!(change.epoch, 4);
    let new = exporter(&host);
    assert_ne!(old, new);

    for (index, guest) in guests.iter_mut().enumerate() {
        let group = guest.group.as_mut().unwrap();
        let processed = group.process(&change.commit).unwrap();
        if index == 1 {
            assert_eq!(processed, Processed::Removed { epoch: 4 });
            assert!(!group.is_active());
            assert_eq!(
                group.export_secret("test", b"ctx", 32),
                Err(MlsError::Inactive)
            );
        } else {
            assert_eq!(
                processed,
                Processed::Commit {
                    epoch: 4,
                    added: Vec::new(),
                    removed: vec![removed_leaf],
                }
            );
            assert_eq!(exporter(group), new);
        }
    }
    assert_eq!(host.members().len(), 3);
}

#[test]
fn processing_a_foreign_commit_advances_the_epoch() {
    let (_host_identity, mut host, mut guests) = room(1);
    let identity = Identity::generate().unwrap();
    let (key_package, _bundle) = KeyPackageBundle::generate(&identity).unwrap();
    let change = host.add_member(&key_package).unwrap();
    let group = guests[0].group.as_mut().unwrap();
    assert_eq!(group.epoch(), 1);
    let processed = group.process(&change.commit).unwrap();
    assert_eq!(group.epoch(), 2);
    let Processed::Commit {
        epoch,
        added,
        removed,
    } = processed
    else {
        panic!("expected a commit");
    };
    assert_eq!(epoch, 2);
    assert_eq!(added.len(), 1);
    assert_eq!(added[0].public_key, identity.public_key());
    assert!(removed.is_empty());
}

#[test]
fn application_messages_reach_other_members() {
    let (_host_identity, mut host, mut guests) = room(2);
    let message = host.create_message(b"hello room").unwrap();
    for guest in &mut guests {
        let processed = guest.group.as_mut().unwrap().process(&message).unwrap();
        assert_eq!(
            processed,
            Processed::Application {
                sender_leaf: host.own_leaf_index(),
                data: b"hello room".to_vec(),
            }
        );
    }
}
