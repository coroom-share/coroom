#![no_main]

use coroom_proto::api::{AVATAR_SIDE_MAX, AVATAR_SIDE_MIN};
use coroom_server::avatar::validate;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let Ok(avatar) = validate(data) else {
        return;
    };
    assert!((AVATAR_SIDE_MIN..=AVATAR_SIDE_MAX).contains(&avatar.side));
    let again = validate(&avatar.png).expect("the server's own PNG is valid");
    assert_eq!(again.png, avatar.png, "re-encoding does not change it");
    assert_eq!(again.version, avatar.version);
});
