use std::net::{IpAddr, SocketAddr};

use coroom_transport::socket::{virtual_addr, virtual_peer};

#[test]
fn virtual_addresses_round_trip_and_never_match_real_ones() {
    for peer in [0, 1, 7, 0x00FF_FFFF] {
        let addr = virtual_addr(peer);
        assert_eq!(virtual_peer(addr), Some(peer));
        let mapped = SocketAddr::new(
            match addr.ip() {
                IpAddr::V4(v4) => v4.to_ipv6_mapped().into(),
                ip => ip,
            },
            addr.port(),
        );
        assert_eq!(virtual_peer(mapped), Some(peer));
    }
    for real in [
        "192.0.2.1:4433",
        "[2001:db8::1]:1",
        "240.0.0.1:4433",
        "10.0.0.1:1",
    ] {
        assert_eq!(virtual_peer(real.parse().expect("address")), None, "{real}");
    }
}
