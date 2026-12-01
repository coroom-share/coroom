use coroom_transport::crypto::domains::{
    DEVICE_CHALLENGE_LENGTH, MAX_HOST_LENGTH, SIGNATURE_DOMAINS,
};
use coroom_transport::proto::api::challenge_message;

#[test]
fn the_device_challenge_is_its_own_signature_domain() {
    let long = "a".repeat(MAX_HOST_LENGTH);
    for host in [
        "coroom.example.com",
        "localhost",
        "127.0.0.1",
        "[::1]",
        "d",
        "dz",
        long.as_str(),
    ] {
        let message = challenge_message(host, &[0x5a; DEVICE_CHALLENGE_LENGTH]);
        let domains: Vec<&str> = SIGNATURE_DOMAINS
            .iter()
            .filter(|domain| domain.admits(&message))
            .map(|domain| domain.name)
            .collect();
        assert_eq!(domains, vec!["device challenge"], "{host}");
    }
}
