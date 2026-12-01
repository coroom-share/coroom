#![allow(clippy::unwrap_used)]

use coroom_crypto::Identity;
use coroom_crypto::mls::{KeyPackageBundle, Processed, RoomGroup};

mod errors;
mod membership;

struct Guest {
    identity: Identity,
    group: Option<RoomGroup>,
}

fn exporter(group: &RoomGroup) -> Vec<u8> {
    group.export_secret("test", b"ctx", 32).unwrap().to_vec()
}

fn room(n: usize) -> (Identity, RoomGroup, Vec<Guest>) {
    let host_identity = Identity::generate().unwrap();
    let mut host = RoomGroup::create(&host_identity).unwrap();
    let mut guests: Vec<Guest> = Vec::new();
    for _ in 0..n {
        let identity = Identity::generate().unwrap();
        let (key_package, bundle) = KeyPackageBundle::generate(&identity).unwrap();
        let change = host.add_member(&key_package).unwrap();
        for guest in &mut guests {
            let processed = guest
                .group
                .as_mut()
                .unwrap()
                .process(&change.commit)
                .unwrap();
            assert!(matches!(processed, Processed::Commit { epoch, .. } if epoch == change.epoch));
        }
        let group = RoomGroup::join(change.welcome.as_ref().unwrap(), bundle).unwrap();
        assert_eq!(change.added.unwrap().public_key, identity.public_key());
        assert_eq!(group.own_leaf_index(), change.added.unwrap().leaf_index);
        guests.push(Guest {
            identity,
            group: Some(group),
        });
    }
    (host_identity, host, guests)
}
