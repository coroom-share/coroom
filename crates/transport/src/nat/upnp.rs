use std::net::{Ipv4Addr, SocketAddrV4};
use std::time::Duration;

use tokio::time::Instant;
use tracing::debug;

use super::Lease;
use super::lease::lifetime_secs;

mod client;
mod description;
mod http;
mod soap;
mod url;

pub(super) use client::{external, map};
pub use description::{
    Control, control_from_description, location_from_response, search_request, xml_text,
};
pub use http::{HttpResponse, request_bytes};
pub use soap::soap_request;
pub use url::Url;

pub const SSDP_MULTICAST: SocketAddrV4 = SocketAddrV4::new(Ipv4Addr::new(239, 255, 255, 250), 1900);
const SERVICES: [&str; 3] = [
    "urn:schemas-upnp-org:service:WANIPConnection:2",
    "urn:schemas-upnp-org:service:WANIPConnection:1",
    "urn:schemas-upnp-org:service:WANPPPConnection:1",
];
const DESCRIPTION: &str = "coroom";
const PORT_ATTEMPTS: usize = 3;
const BLOCKING_TIMEOUT: Duration = Duration::from_secs(1);
const MAX_RESPONSE: usize = 256 * 1024;

pub(super) async fn renew(lease: &Lease, lifetime: Duration) -> Result<Option<Duration>, String> {
    let Lease::Upnp {
        control,
        client,
        internal,
        external,
        lease_s,
    } = lease
    else {
        return Err("not UPnP".to_owned());
    };
    if *lease_s == 0 {
        return Ok(None);
    }
    let lease_s = lifetime_secs(lifetime);
    let deadline = Instant::now() + Duration::from_secs(5);
    soap::add_mapping(
        control,
        SocketAddrV4::new(*client, *internal),
        *external,
        lease_s,
        deadline,
    )
    .await
    .map(|()| Some(Duration::from_secs(u64::from(lease_s))))
    .map_err(|err| err.to_string())
}

pub(super) fn delete_blocking(lease: &Lease) {
    let Lease::Upnp {
        control, external, ..
    } = lease
    else {
        return;
    };
    let request = soap_request(
        control,
        "DeletePortMapping",
        &[
            ("NewRemoteHost", String::new()),
            ("NewExternalPort", external.to_string()),
            ("NewProtocol", "UDP".to_owned()),
        ],
    );
    if let Err(err) = http::exchange_blocking(&control.url, &request, BLOCKING_TIMEOUT) {
        debug!(error = %err, "could not delete the UPnP mapping");
    }
}

#[cfg(test)]
mod tests;
