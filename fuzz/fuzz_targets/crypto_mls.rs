#![no_main]

use std::sync::Mutex;

use coroom_crypto::{Identity, KeyPackageBundle, RoomGroup};
use coroom_fuzz::Bytes;
use libfuzzer_sys::fuzz_target;

struct Room {
    host: RoomGroup,
    guest: RoomGroup,
}

fn room() -> Room {
    let host_identity = Identity::generate().expect("host");
    let guest_identity = Identity::generate().expect("guest");
    let mut host = RoomGroup::create(&host_identity).expect("group");
    let (key_package, bundle) = KeyPackageBundle::generate(&guest_identity).expect("KeyPackage");
    let change = host.add_member(&key_package).expect("add member");
    let welcome = change.welcome.expect("Welcome");
    let guest = RoomGroup::join(&welcome, bundle).expect("join");
    Room { host, guest }
}

static ROOM: Mutex<Option<Room>> = Mutex::new(None);

fuzz_target!(|data: &[u8]| {
    let mut input = Bytes::new(data);
    let mode = input.u8();
    let message = input.rest();
    let mut slot = ROOM.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let room = slot.get_or_insert_with(room);
    let epoch = (room.host.epoch(), room.guest.epoch());
    match mode % 4 {
        0 => {
            if room.guest.process(message).is_err() {
                assert_eq!(
                    room.guest.epoch(),
                    epoch.1,
                    "an error does not change the epoch"
                );
            }
        }
        1 => {
            if room.host.process(message).is_err() {
                assert_eq!(
                    room.host.epoch(),
                    epoch.0,
                    "an error does not change the epoch"
                );
            }
        }
        2 => {
            let identity = Identity::generate().expect("identity");
            let (_, bundle) = KeyPackageBundle::generate(&identity).expect("KeyPackage");
            let _ = RoomGroup::join(message, bundle);
        }
        _ => {
            if room.host.add_member(message).is_err() {
                assert_eq!(
                    room.host.epoch(),
                    epoch.0,
                    "an error does not change the epoch"
                );
            }
        }
    }
    if !room.guest.is_active() || !room.host.is_active() || room.host.members().len() > 8 {
        *slot = None;
    }
});
