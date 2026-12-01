use coroom_crypto::Identity;
use coroom_crypto::mls::{KeyPackageBundle, MlsError, RoomGroup};

use super::room;

#[test]
fn corrupt_messages_return_errors_not_panics() {
    let (_host_identity, mut host, mut guests) = room(1);
    let identity = Identity::generate().unwrap();
    let (key_package, _bundle) = KeyPackageBundle::generate(&identity).unwrap();
    let change = host.add_member(&key_package).unwrap();
    let group = guests[0].group.as_mut().unwrap();

    assert!(group.process(&[]).is_err());
    assert!(group.process(b"garbage").is_err());
    for position in [0, 5, change.commit.len() / 2, change.commit.len() - 1] {
        let mut corrupt = change.commit.clone();
        corrupt[position] ^= 0x40;
        assert!(group.process(&corrupt).is_err(), "byte {position}");
    }
    assert!(
        group
            .process(&change.commit[..change.commit.len() - 3])
            .is_err()
    );
    assert_eq!(group.epoch(), 1);
    let r = group.process(&change.commit);
    assert!(r.is_ok(), "{r:?}");
    assert_eq!(group.epoch(), 2);

    assert!(host.add_member(b"not a key package").is_err());
    let (_kp, bundle) = KeyPackageBundle::generate(&identity).unwrap();
    assert!(RoomGroup::join(b"garbage", bundle).is_err());
    let (_kp, bundle) = KeyPackageBundle::generate(&identity).unwrap();
    assert_eq!(
        RoomGroup::join(&change.commit, bundle).unwrap_err(),
        MlsError::NotAWelcome
    );
}

#[test]
fn rejects_duplicates_self_removal_and_guest_commits() {
    let (_host_identity, mut host, mut guests) = room(1);
    let guest_identity = &guests[0].identity;
    let (again, _bundle) = KeyPackageBundle::generate(guest_identity).unwrap();
    assert_eq!(
        host.add_member(&again).unwrap_err(),
        MlsError::AlreadyMember
    );
    assert_eq!(
        host.remove_member(host.own_leaf_index()).unwrap_err(),
        MlsError::CannotRemoveSelf
    );
    assert_eq!(
        host.remove_member(42).unwrap_err(),
        MlsError::UnknownMember(42)
    );

    let other = Identity::generate().unwrap();
    let (key_package, _bundle) = KeyPackageBundle::generate(&other).unwrap();
    let group = guests[0].group.as_mut().unwrap();
    assert!(matches!(
        group.add_member(&key_package),
        Err(MlsError::UnauthorizedCommit { .. })
    ));
}

#[test]
fn welcome_needs_the_matching_key_package_state() {
    let host_identity = Identity::generate().unwrap();
    let mut host = RoomGroup::create(&host_identity).unwrap();
    let guest = Identity::generate().unwrap();
    let (key_package, _bundle) = KeyPackageBundle::generate(&guest).unwrap();
    let change = host.add_member(&key_package).unwrap();
    let (_other, other_bundle) = KeyPackageBundle::generate(&guest).unwrap();
    assert!(RoomGroup::join(change.welcome.as_ref().unwrap(), other_bundle).is_err());
}
