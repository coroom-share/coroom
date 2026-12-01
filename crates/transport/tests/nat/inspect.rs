use std::net::{Ipv4Addr, SocketAddrV4};
use std::time::Duration;

use coroom_transport::nat::{
    Mapper, Mapping, MappingOutcome, MappingProtocol, MappingReport, NATPMP_EXTERNAL_REQUEST,
};

use super::fake_upnp::{next_action, upnp_server};
use super::pmp::natpmp_reply;
use super::{EXTERNAL, udp_server};

#[test]
fn the_report_reads_well() {
    let internal = SocketAddrV4::new(Ipv4Addr::new(192, 168, 1, 10), 47_000);
    let gateway = Ipv4Addr::new(192, 168, 1, 1);
    let mapped = MappingReport {
        gateway: Some(gateway),
        internal: Some(internal),
        outcome: MappingOutcome::Mapped(Mapping {
            external: SocketAddrV4::new(Ipv4Addr::new(100, 64, 3, 4), 47_000),
            protocol: MappingProtocol::Pcp,
            lifetime: Some(Duration::from_secs(7200)),
        }),
    };
    assert_eq!(
        mapped.to_string(),
        "UDP port 47000 opened on router 192.168.1.1 via PCP: 100.64.3.4:47000 (2 h)"
    );
    assert_eq!(mapped.external_ip(), Some(Ipv4Addr::new(100, 64, 3, 4)));
    let silent = MappingReport {
        gateway: Some(gateway),
        internal: Some(internal),
        outcome: MappingOutcome::NoResponse,
    };
    assert!(
        silent
            .to_string()
            .contains("did not answer UPnP, NAT-PMP or PCP")
    );
    assert!(silent.mapping().is_none());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn e_inspecting_the_router_opens_no_port() {
    let (gateway, mut requests) = udp_server(natpmp_reply).await;
    let (ssdp, mut actions) = upnp_server().await;
    let inspection = Mapper::new()
        .with_gateway(gateway)
        .with_ssdp(ssdp)
        .with_timeout(Duration::from_secs(2))
        .inspect()
        .await;
    assert_eq!(
        *inspection.gateway.as_ref().expect("gateway"),
        *gateway.ip()
    );
    let mut answers = inspection.answers.clone();
    answers.sort_by_key(|(protocol, _)| protocol.to_string());
    assert_eq!(
        answers,
        vec![
            (MappingProtocol::NatPmp, EXTERNAL),
            (MappingProtocol::Upnp, EXTERNAL)
        ]
    );
    assert!(
        inspection.to_string().contains("no port was opened"),
        "{inspection}"
    );
    while let Ok(request) = requests.try_recv() {
        assert_eq!(
            request, NATPMP_EXTERNAL_REQUEST,
            "only the address is asked"
        );
    }
    let (action, _) = next_action(&mut actions).await;
    assert_eq!(action, "GetExternalIPAddress");
    assert!(actions.try_recv().is_err(), "no other UPnP action");
}
