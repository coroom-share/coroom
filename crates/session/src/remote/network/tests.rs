use std::net::{Ipv4Addr, SocketAddrV4};
use std::time::Duration;

use coroom_transport::ServerTrust;
use coroom_transport::nat::{Mapping, MappingOutcome, MappingProtocol, MappingReport};

use super::wan_candidate;
use crate::remote::RemoteConfig;

#[test]
fn the_wan_candidate_is_the_open_port_or_a_manual_forward() {
    let report = |outcome| MappingReport {
        gateway: Some(Ipv4Addr::new(192, 168, 1, 1)),
        internal: Some(SocketAddrV4::new(Ipv4Addr::new(192, 168, 1, 10), 47_000)),
        outcome,
    };
    let mut config = RemoteConfig::new(
        "https://coroom.example.com",
        "change-me",
        ServerTrust::Fingerprint("00".repeat(32)),
    );
    config.port_mapping = false;
    let mapped = report(MappingOutcome::Mapped(Mapping {
        external: SocketAddrV4::new(Ipv4Addr::new(100, 64, 3, 4), 47_001),
        protocol: MappingProtocol::Pcp,
        lifetime: Some(Duration::from_secs(7200)),
    }));
    assert_eq!(
        wan_candidate(&config, &mapped),
        Some("100.64.3.4:47001".parse().unwrap())
    );
    let external_only = report(MappingOutcome::ExternalOnly {
        external: Ipv4Addr::new(203, 0, 113, 9),
        protocol: MappingProtocol::Upnp,
        error: "port opening not allowed".to_owned(),
    });
    assert_eq!(
        wan_candidate(&config, &external_only),
        None,
        "without a fixed port it does not count"
    );
    config.bind = Some("[::]:47000".parse().unwrap());
    assert_eq!(
        wan_candidate(&config, &external_only),
        Some("203.0.113.9:47000".parse().unwrap())
    );
    assert_eq!(
        wan_candidate(&config, &report(MappingOutcome::NoResponse)),
        None
    );
}
