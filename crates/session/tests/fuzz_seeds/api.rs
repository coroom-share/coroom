use coroom_session::transport::proto::api::{
    AddFriend, CreateInvitation, CreateUser, LoginRequest, SetPassword, SetupRequest, UpdateUser,
};

use crate::common::{Seeds, json, prefixed};
use crate::png::gray_png;

pub fn api(seeds: &mut Seeds) {
    let setup = json(&SetupRequest {
        username: "admin".to_owned(),
        password: "change-me-please".to_owned(),
        display_name: Some("Administrator".to_owned()),
    });
    let login = json(&LoginRequest {
        username: "ana".to_owned(),
        password: "change-me-please".to_owned(),
        public_key: Some("00".repeat(32)),
        device_name: Some("laptop".to_owned()),
    });
    let create = json(&CreateUser {
        username: "bea".to_owned(),
        password: "change-me-please".to_owned(),
        display_name: Some("Bea".to_owned()),
        is_admin: false,
    });
    let update = json(&UpdateUser {
        display_name: Some("Bea B.".to_owned()),
        is_admin: Some(false),
        disabled: Some(true),
    });
    let password = json(&SetPassword {
        password: "another-long-password".to_owned(),
    });
    let invitation = json(&CreateInvitation {
        hours: Some(24),
        note: "for Ana".to_owned(),
    });
    let friend = json(&AddFriend {
        username: "ana".to_owned(),
    });
    for (kind, name, body) in [
        (0u8, "setup", &setup),
        (1, "login", &login),
        (7, "create-user", &create),
        (8, "update-user", &update),
        (9, "password", &password),
        (10, "invitation", &invitation),
        (6, "friend", &friend),
    ] {
        seeds.write("proto_api", name, &prefixed(&[kind], body));
    }
    seeds.write("proto_api", "hex", &prefixed(&[23], b"00ffAB12"));
    for (name, method, auth, path, body) in [
        ("health", 0u8, 0u8, "/health", &b""[..]),
        ("version", 0, 0, "/version", b""),
        ("admin", 0, 0, "/admin/", b""),
        ("setup", 1, 0, "setup", setup.as_slice()),
        ("login", 1, 0, "auth/login", login.as_slice()),
        ("users", 0, 1, "admin/users", b""),
        ("create-user", 1, 1, "admin/users", create.as_slice()),
        ("update", 2, 1, "admin/users/2", update.as_slice()),
        (
            "password",
            1,
            1,
            "admin/users/2/password",
            password.as_slice(),
        ),
        (
            "invitation",
            1,
            1,
            "admin/invitations",
            invitation.as_slice(),
        ),
        ("usage", 0, 1, "admin/usage?month=2026-10", b""),
        ("rooms", 0, 1, "admin/rooms", b""),
        ("me", 0, 1, "me", b""),
        ("friend", 1, 1, "friends", friend.as_slice()),
        ("fake-token", 0, 2, "me", b""),
        ("delete", 3, 1, "me/devices/1", b""),
    ] {
        let mut request = vec![method, auth];
        request.extend_from_slice(path.as_bytes());
        request.push(0);
        request.extend_from_slice(body);
        seeds.write("server_api", name, &request);
    }
    let mut avatar = vec![4, 1];
    avatar.extend_from_slice(b"me/avatar\0");
    avatar.extend_from_slice(&gray_png((32, 32), (32, 32)));
    seeds.write("server_api", "avatar", &avatar);
}
