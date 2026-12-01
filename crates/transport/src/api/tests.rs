use coroom_proto::api::API_PREFIX;

use super::ApiClient;
use crate::tls::ServerTrust;

#[test]
fn uris_carry_the_prefix_and_authority() {
    let client = ApiClient::new(
        "https://coroom.example.com",
        ServerTrust::Fingerprint("00".repeat(32)),
    )
    .expect("client");
    assert_eq!(
        client.uri(&format!("{API_PREFIX}/me")),
        "https://coroom.example.com:443/api/v1/me"
    );
    assert_eq!(
        client.uri("/health"),
        "https://coroom.example.com:443/health"
    );
    assert_eq!(client.tcp_port, 443);
    let client = client.with_tcp_port(8443).with_token("change-me");
    assert_eq!(client.tcp_port, 8443);
    assert_eq!(client.token(), Some("change-me"));
    assert!(!format!("{client:?}").contains("change-me"));
}
