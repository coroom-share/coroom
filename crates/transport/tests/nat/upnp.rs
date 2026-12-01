use std::time::Duration;

use coroom_transport::nat::{Mapper, MappingProtocol};

use super::fake_upnp::{next_action, upnp_server};
use super::{EXTERNAL, INTERNAL_PORT, TIMEOUT, closed_udp_port};

fn xml_value(body: &str, tag: &str) -> String {
    coroom_transport::nat::xml_text(body, tag)
        .unwrap_or_default()
        .to_owned()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn c_upnp_maps_when_the_gateway_has_no_pcp() {
    let (ssdp, mut actions) = upnp_server().await;
    let mapper = Mapper::new()
        .with_gateway(closed_udp_port())
        .with_ssdp(ssdp)
        .with_timeout(TIMEOUT);
    let mapping = mapper.map(INTERNAL_PORT).await;
    let report = mapping.report().clone();
    let granted = report.mapping().unwrap_or_else(|| panic!("{report}"));
    assert_eq!(granted.protocol, MappingProtocol::Upnp);
    assert_eq!(*granted.external.ip(), EXTERNAL);
    assert!(
        granted.external.port() != INTERNAL_PORT && granted.external.port() >= 49_152,
        "after the 718 another port is requested: {}",
        granted.external
    );
    assert_eq!(granted.lifetime, Some(Duration::from_secs(7200)));

    let (first, _) = next_action(&mut actions).await;
    assert_eq!(first, "GetExternalIPAddress");
    let (second, body) = next_action(&mut actions).await;
    assert_eq!(second, "AddPortMapping");
    assert_eq!(
        xml_value(&body, "NewExternalPort"),
        INTERNAL_PORT.to_string()
    );
    assert_eq!(
        xml_value(&body, "NewInternalPort"),
        INTERNAL_PORT.to_string()
    );
    assert_eq!(xml_value(&body, "NewInternalClient"), "127.0.0.1");
    assert_eq!(xml_value(&body, "NewProtocol"), "UDP");
    let (third, body) = next_action(&mut actions).await;
    assert_eq!(third, "AddPortMapping");
    assert_eq!(
        xml_value(&body, "NewExternalPort"),
        granted.external.port().to_string()
    );

    drop(mapping);
    let (deleted, body) = next_action(&mut actions).await;
    assert_eq!(deleted, "DeletePortMapping");
    assert_eq!(
        xml_value(&body, "NewExternalPort"),
        granted.external.port().to_string()
    );
}
