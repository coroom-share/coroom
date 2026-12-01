use std::net::{Ipv4Addr, SocketAddrV4};

use super::{parse_pcp_map, pcp_map_request, pcp_result_text};

#[test]
fn pcp_map_requests_follow_rfc_6887() {
    let nonce = [7u8; 12];
    let request = pcp_map_request(
        Ipv4Addr::new(192, 168, 1, 10),
        &nonce,
        47_000,
        SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, 0),
        7200,
    );
    assert_eq!(request[0], 2);
    assert_eq!(request[1], 1);
    assert_eq!(&request[4..8], &7200u32.to_be_bytes());
    assert_eq!(&request[8..20], &[0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xff, 0xff]);
    assert_eq!(&request[20..24], &[192, 168, 1, 10]);
    assert_eq!(&request[24..36], &nonce);
    assert_eq!(request[36], 17);
    assert_eq!(&request[40..42], &47_000u16.to_be_bytes());

    let mut reply = request;
    reply[1] = 0x81;
    reply[3] = 0;
    reply[4..8].copy_from_slice(&3600u32.to_be_bytes());
    reply[42..44].copy_from_slice(&47_001u16.to_be_bytes());
    reply[44..60].copy_from_slice(&Ipv4Addr::new(100, 64, 3, 4).to_ipv6_mapped().octets());
    let parsed = parse_pcp_map(&reply).expect("response");
    assert_eq!(parsed.result, 0);
    assert_eq!(parsed.lifetime_s, 3600);
    assert_eq!(parsed.nonce, nonce);
    assert_eq!(parsed.internal, 47_000);
    assert_eq!(
        parsed.external,
        SocketAddrV4::new(Ipv4Addr::new(100, 64, 3, 4), 47_001)
    );
    assert!(parse_pcp_map(&reply[..59]).is_err());
    assert_eq!(pcp_result_text(2), "not authorized");
}
