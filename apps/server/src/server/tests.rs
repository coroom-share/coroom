use std::net::SocketAddr;

use super::ipv4_fallback;

#[test]
fn only_the_ipv6_wildcard_falls_back_to_ipv4() {
    let wildcard: SocketAddr = "[::]:4433".parse().expect("address");
    assert_eq!(
        ipv4_fallback(wildcard),
        Some("0.0.0.0:4433".parse().expect("address"))
    );
    assert_eq!(ipv4_fallback("[::1]:4433".parse().expect("address")), None);
    assert_eq!(
        ipv4_fallback("0.0.0.0:4433".parse().expect("address")),
        None
    );
}
