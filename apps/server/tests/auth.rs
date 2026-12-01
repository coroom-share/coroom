use std::net::IpAddr;

use coroom_server::auth::{
    Action, AuthState, MAX_FAILURES, MAX_FRIEND_REQUESTS, clean_device_name, constant_time_eq,
    dummy_verify, hash_password, invitation_hash, new_invitation_code, new_token, token_hash,
    validate_display_name, validate_password, validate_username, verify_password,
};

#[test]
fn passwords_hash_with_argon2id_and_verify() {
    let hash = hash_password("change-me-please").expect("hash");
    assert!(
        hash.starts_with("$argon2id$v=19$m=19456,t=2,p=1$"),
        "{hash}"
    );
    assert!(verify_password("change-me-please", &hash));
    assert!(!verify_password("change-me-pleasE", &hash));
    assert!(!verify_password("change-me-please", "not PHC"));
    dummy_verify("anything");
}

#[test]
fn tokens_are_random_hex_and_hashed() {
    let (a, hash_a) = new_token().expect("token");
    let (b, _) = new_token().expect("token");
    assert_ne!(a, b);
    assert_eq!(a.len(), 64);
    assert_eq!(token_hash(&a), hash_a);
    assert!(constant_time_eq("change-me", "change-me"));
    assert!(!constant_time_eq("change-me", "change-mf"));
    assert!(!constant_time_eq("change", "change-me"));
}

#[test]
fn invitation_codes_are_readable_and_normalised() {
    let code = new_invitation_code().expect("code");
    assert_eq!(code.len(), 14);
    assert_eq!(code.matches('-').count(), 2);
    let lower = code.to_ascii_lowercase().replace('-', " ");
    assert_eq!(invitation_hash(&code), invitation_hash(&lower));
}

#[test]
fn names_and_passwords_are_validated() {
    assert_eq!(validate_username(" ana_1 "), Ok("ana_1".to_owned()));
    assert!(validate_username("an").is_err());
    assert!(validate_username("ana pérez").is_err());
    assert!(validate_display_name("Ana Pérez").is_ok());
    assert!(validate_display_name("  ").is_err());
    assert!(validate_password("short").is_err());
    assert!(validate_password("eleven-char").is_err());
    assert!(validate_password("eleven-char!").is_ok());
    assert_eq!(clean_device_name(None), "device");
    assert_eq!(clean_device_name(Some(" laptop\n")), "laptop");
}

#[test]
fn five_failures_per_minute_lock_the_account_and_the_ip() {
    let state = AuthState::default();
    let ip: IpAddr = "192.0.2.1".parse().expect("ip");
    let other: IpAddr = "192.0.2.2".parse().expect("ip");
    for _ in 0..MAX_FAILURES {
        assert!(!state.limited("ana", ip));
        state.failed("ana", ip);
    }
    assert!(state.limited("ANA", other), "per account");
    assert!(state.limited("bea", ip), "per IP");
    assert!(!state.limited("bea", other));
}

#[test]
fn actions_that_notify_others_have_a_cap_per_account() {
    let state = AuthState::default();
    for _ in 0..MAX_FRIEND_REQUESTS {
        assert!(state.allow(Action::FriendRequest, 1));
    }
    assert!(!state.allow(Action::FriendRequest, 1), "account cap");
    assert!(
        state.allow(Action::FriendRequest, 2),
        "other account not capped"
    );
    assert!(
        state.allow(Action::AvatarChange, 1),
        "other action not capped"
    );
}

#[test]
fn challenges_are_single_use() {
    let state = AuthState::default();
    let (id, bytes) = state
        .issue_challenge(1, [2; 32], "laptop".into())
        .expect("challenge");
    let pending = state.take_challenge(&id).expect("pending");
    assert_eq!(pending.challenge, bytes);
    assert_eq!(pending.public_key, [2; 32]);
    assert!(state.take_challenge(&id).is_none());
    assert!(state.take_challenge("other").is_none());
}
