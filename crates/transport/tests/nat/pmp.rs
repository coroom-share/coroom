use std::net::{Ipv4Addr, SocketAddrV4};
use std::time::Duration;

use coroom_transport::nat::{
    Mapper, MappingProtocol, NATPMP_EXTERNAL_REQUEST, NatPmpResponse, PCP_OP_MAP, PCP_VERSION,
    natpmp_map_request, parse_natpmp, parse_pcp_map,
};

use super::{EXTERNAL, INTERNAL_PORT, TIMEOUT, closed_udp_port, udp_server, wait_for};

fn pcp_granted(request: &[u8]) -> Vec<u8> {
    let mut reply = request.to_vec();
    reply[1] = PCP_OP_MAP | 0x80;
    reply[2] = 0;
    reply[3] = 0;
    reply[8..12].copy_from_slice(&1234u32.to_be_bytes());
    reply[12..24].fill(0);
    let internal = [reply[40], reply[41]];
    reply[42..44].copy_from_slice(&internal);
    reply[44..60].copy_from_slice(&EXTERNAL.to_ipv6_mapped().octets());
    reply
}

pub(super) fn natpmp_reply(request: &[u8]) -> Option<Vec<u8>> {
    match request {
        [0, 0] => {
            let mut reply = vec![0u8, 128, 0, 0, 0, 0, 0, 10];
            reply.extend_from_slice(&EXTERNAL.octets());
            Some(reply)
        }
        [0, 1, _, _, internal @ .., _, _, _, _, _, _] if internal.len() >= 2 => {
            let mut reply = vec![0u8, 129, 0, 0, 0, 0, 0, 10];
            reply.extend_from_slice(&internal[..2]);
            reply.extend_from_slice(&[0xC0, 0x00]);
            reply.extend_from_slice(&3600u32.to_be_bytes());
            Some(reply)
        }
        _ if request.first() == Some(&PCP_VERSION) => Some(vec![0u8, 0x81, 0, 1, 0, 0, 0, 10]),
        _ => None,
    }
}

#[test]
fn natpmp_messages_follow_rfc_6886() {
    let request = natpmp_map_request(47_000, 47_000, 7200);
    assert_eq!(&request[..4], &[0, 1, 0, 0]);
    assert_eq!(&request[4..6], &47_000u16.to_be_bytes());
    assert_eq!(&request[8..12], &7200u32.to_be_bytes());

    let mut external = vec![0u8, 128, 0, 0, 0, 0, 0, 10];
    external.extend_from_slice(&[203, 0, 113, 9]);
    assert_eq!(
        parse_natpmp(&external).expect("external"),
        NatPmpResponse::External {
            result: 0,
            ip: Ipv4Addr::new(203, 0, 113, 9),
        }
    );
    let mut map = vec![0u8, 129, 0, 0, 0, 0, 0, 10];
    map.extend_from_slice(&47_000u16.to_be_bytes());
    map.extend_from_slice(&47_002u16.to_be_bytes());
    map.extend_from_slice(&3600u32.to_be_bytes());
    assert_eq!(
        parse_natpmp(&map).expect("mapping"),
        NatPmpResponse::Map {
            result: 0,
            internal: 47_000,
            external: 47_002,
            lifetime_s: 3600,
        }
    );
    let unsupported = [0u8, 0, 0, 1, 0, 0, 0, 0];
    assert_eq!(
        parse_natpmp(&unsupported).expect("error"),
        NatPmpResponse::Error { result: 1 }
    );
    assert!(parse_natpmp(&[2, 0, 0, 0, 0, 0, 0, 0]).is_err());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_pcp_gateway_maps_the_port_and_the_mapping_is_deleted_on_drop() {
    let (gateway, mut requests) =
        udp_server(|request| (request.first() == Some(&PCP_VERSION)).then(|| pcp_granted(request)))
            .await;
    let mapper = Mapper::new()
        .with_gateway(gateway)
        .with_ssdp(closed_udp_port())
        .with_timeout(TIMEOUT);
    let mapping = mapper.map(INTERNAL_PORT).await;
    let report = mapping.report().clone();
    let granted = report.mapping().unwrap_or_else(|| panic!("{report}"));
    assert_eq!(granted.protocol, MappingProtocol::Pcp);
    assert_eq!(granted.external, SocketAddrV4::new(EXTERNAL, INTERNAL_PORT));
    assert_eq!(granted.lifetime, Some(Duration::from_secs(7200)));
    assert_eq!(report.gateway, Some(Ipv4Addr::LOCALHOST));
    assert_eq!(
        report.internal,
        Some(SocketAddrV4::new(Ipv4Addr::LOCALHOST, INTERNAL_PORT))
    );
    let request = wait_for(&mut requests, "the MAP request", |r| r.len() == 60).await;
    assert_eq!(
        &request[8..24],
        &Ipv4Addr::LOCALHOST.to_ipv6_mapped().octets()
    );

    drop(mapping);
    let deletion = wait_for(&mut requests, "the deletion", |r| {
        r.len() == 60 && r[4..8] == [0, 0, 0, 0]
    })
    .await;
    assert_eq!(&deletion[24..36], &request[24..36], "same nonce");
    assert_eq!(&deletion[40..42], &INTERNAL_PORT.to_be_bytes());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn b_a_nat_pmp_only_gateway_answers_the_fallback() {
    let (gateway, mut requests) = udp_server(natpmp_reply).await;
    let mapper = Mapper::new()
        .with_gateway(gateway)
        .with_ssdp(closed_udp_port())
        .with_timeout(TIMEOUT);
    let mapping = mapper.map(INTERNAL_PORT).await;
    let report = mapping.report().clone();
    let granted = report.mapping().unwrap_or_else(|| panic!("{report}"));
    assert_eq!(granted.protocol, MappingProtocol::NatPmp);
    assert_eq!(granted.external, SocketAddrV4::new(EXTERNAL, 0xC000));
    assert_eq!(granted.lifetime, Some(Duration::from_secs(3600)));
    let first = tokio::time::timeout(TIMEOUT, requests.recv())
        .await
        .expect("first in time")
        .expect("first");
    assert!(
        parse_pcp_map(&pcp_granted(&first)).is_ok(),
        "PCP is tried first"
    );
    wait_for(&mut requests, "the external address", |r| {
        r == NATPMP_EXTERNAL_REQUEST
    })
    .await;
    let map = wait_for(&mut requests, "the NAT-PMP mapping", |r| {
        r.len() == 12 && r[1] == 1
    })
    .await;
    assert_eq!(&map[4..6], &INTERNAL_PORT.to_be_bytes());
    assert!(parse_natpmp(&natpmp_reply(&map).expect("response")).is_ok());

    drop(mapping);
    let deletion = wait_for(&mut requests, "the deletion", |r| {
        r.len() == 12 && r[1] == 1 && r[8..12] == [0, 0, 0, 0]
    })
    .await;
    assert_eq!(&deletion[6..8], &[0, 0], "external port 0 on deletion");
    let finished =
        tokio::task::spawn_blocking(|| coroom_transport::nat::wait_for_deletions(TIMEOUT))
            .await
            .expect("wait");
    assert!(finished, "the deletion finished");
}
