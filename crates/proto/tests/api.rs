use coroom_proto::api::{
    LoginRequest, UpdateUser, User, avatar_path, avatar_version, challenge_message,
};

#[test]
fn optional_fields_are_optional_in_json() {
    let login: LoginRequest =
        serde_json::from_str(r#"{"username":"ana","password":"change-me-please"}"#).expect("JSON");
    assert_eq!(login.public_key, None);
    let text = serde_json::to_string(&login).expect("JSON");
    assert!(!text.contains("public_key"), "{text}");
    let update: UpdateUser = serde_json::from_str(r#"{"disabled":true}"#).expect("JSON");
    assert_eq!(update.disabled, Some(true));
    assert_eq!(update.is_admin, None);
}

#[test]
fn avatar_versions_fit_a_json_number() {
    assert_eq!(avatar_version(&[0xff; 32]), (1 << 53) - 1);
    assert_eq!(avatar_version(&[0; 32]), 0);
    let mut digest = [0u8; 32];
    digest[6] = 0x08;
    assert_eq!(avatar_version(&digest), 1);
    let user: User =
        serde_json::from_str(r#"{"id":1,"username":"ana","display_name":"Ana","is_admin":false}"#)
            .expect("JSON without avatar");
    assert_eq!(user.avatar, None);
    let text = serde_json::to_string(&User {
        avatar: Some((1 << 53) - 1),
        ..user
    })
    .expect("JSON");
    assert!(text.contains(r#""avatar":9007199254740991"#), "{text}");
    assert_eq!(avatar_path(7), "/users/7/avatar");
}

#[test]
fn the_challenge_message_is_host_then_challenge() {
    assert_eq!(
        challenge_message("coroom.example.com", &[1, 2]),
        b"coroom.example.com\x01\x02".to_vec()
    );
}
