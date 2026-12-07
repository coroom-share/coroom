use coroom_session::transport::crypto::sframe::{MEDIA_KEY_LENGTH, MediaKey, MediaKeyRing};
use coroom_session::transport::crypto::{Identity, KeyPackageBundle, RoomGroup};

use crate::common::{Seeds, chunks, prefixed};

fn sframe_ring(own: u32) -> MediaKeyRing {
    let ring = MediaKeyRing::new();
    ring.set_own_leaf(own).expect("own leaf");
    for epoch in [1u64, 2] {
        let members: Vec<(u32, MediaKey)> = (0..3u32)
            .map(|leaf| {
                (
                    leaf,
                    MediaKey::new([epoch as u8 * 16 + leaf as u8; MEDIA_KEY_LENGTH]),
                )
            })
            .collect();
        ring.install_epoch(epoch, &members).expect("epoch");
    }
    ring
}

pub fn sframe(seeds: &mut Seeds, payload: &[u8]) {
    let frames: Vec<Vec<u8>> = (0..3u32)
        .map(|leaf| {
            sframe_ring(leaf)
                .encryptor()
                .encrypt(leaf as u8, &payload[..50 + leaf as usize])
                .expect("encrypt")
        })
        .collect();
    seeds.write(
        "crypto_sframe",
        "valid-packets",
        &prefixed(&[0], &chunks(frames.iter().map(Vec::as_slice))),
    );
    seeds.write(
        "crypto_sframe",
        "encrypt",
        &prefixed(&[1, 2, 7, 0, 5], payload),
    );
}

pub fn mls(seeds: &mut Seeds) -> (Vec<u8>, Vec<u8>) {
    let host = Identity::generate().expect("host");
    let mut group = RoomGroup::create(&host).expect("group");
    let first = Identity::generate().expect("guest");
    let (key_package, bundle) = KeyPackageBundle::generate(&first).expect("KeyPackage");
    let change = group.add_member(&key_package).expect("add");
    let welcome = change.welcome.clone().expect("Welcome");
    let mut member = RoomGroup::join(&welcome, bundle).expect("join");
    let second = Identity::generate().expect("other");
    let (other_package, _) = KeyPackageBundle::generate(&second).expect("KeyPackage");
    let add = group.add_member(&other_package).expect("add");
    let application = member.create_message(b"hello").expect("application");
    seeds.write("crypto_mls", "commit", &prefixed(&[0], &add.commit));
    seeds.write("crypto_mls", "application", &prefixed(&[1], &application));
    seeds.write("crypto_mls", "welcome", &prefixed(&[2], &welcome));
    seeds.write("crypto_mls", "key-package", &prefixed(&[3], &key_package));
    (key_package, add.commit)
}
