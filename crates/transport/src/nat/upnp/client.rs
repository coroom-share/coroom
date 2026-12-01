use std::net::{Ipv4Addr, SocketAddrV4};
use std::time::Duration;

use tokio::net::UdpSocket;
use tokio::time::Instant;
use tracing::debug;

use super::http::exchange;
use super::soap::{add_mapping, external_ip};
use super::{
    Control, PORT_ATTEMPTS, Url, control_from_description, location_from_response, request_bytes,
    search_request,
};
use crate::nat::lease::lifetime_secs;
use crate::nat::{Failure, Lease, Mapping, MappingProtocol};

fn random_high_port() -> u16 {
    let mut bytes = [0u8; 2];
    let _ = getrandom::fill(&mut bytes);
    49_152 + (u16::from_be_bytes(bytes) % 16_384)
}

fn refused(error: String, external: Option<Ipv4Addr>) -> Failure {
    Failure::Refused {
        protocol: MappingProtocol::Upnp,
        error,
        external,
    }
}

async fn find_control(
    ssdp: SocketAddrV4,
    local: Ipv4Addr,
    deadline: Instant,
) -> Result<Control, Failure> {
    let location = discover(ssdp, local, deadline).await?;
    let location = Url::parse(&location).map_err(|err| refused(err, None))?;
    let request = request_bytes("GET", &location, &[], b"");
    let description = exchange(&location, &request, deadline)
        .await
        .map_err(|err| refused(format!("router description: {err}"), None))?;
    let control =
        control_from_description(&description.body, &location).map_err(|err| refused(err, None))?;
    debug!(%control.url, service = %control.service, "router UPnP service");
    Ok(control)
}

pub(crate) async fn external(
    ssdp: SocketAddrV4,
    local: Ipv4Addr,
    deadline: Instant,
) -> Result<Ipv4Addr, Failure> {
    let control = find_control(ssdp, local, deadline).await?;
    external_ip(&control, deadline)
        .await
        .map_err(|err| refused(format!("external address: {err}"), None))
}

pub(crate) async fn map(
    ssdp: SocketAddrV4,
    internal: SocketAddrV4,
    lifetime: Duration,
    deadline: Instant,
) -> Result<(Mapping, Lease), Failure> {
    let control = find_control(ssdp, *internal.ip(), deadline).await?;
    let external_ip = external_ip(&control, deadline)
        .await
        .map_err(|err| refused(format!("external address: {err}"), None))?;
    let mut external_port = internal.port();
    let mut lease_s = lifetime_secs(lifetime);
    let mut last_error = None;
    for attempt in 0..PORT_ATTEMPTS {
        match add_mapping(&control, internal, external_port, lease_s, deadline).await {
            Ok(()) => {
                let lease = Lease::Upnp {
                    control,
                    client: *internal.ip(),
                    internal: internal.port(),
                    external: external_port,
                    lease_s,
                };
                let mapping = Mapping {
                    external: SocketAddrV4::new(external_ip, external_port),
                    protocol: MappingProtocol::Upnp,
                    lifetime: (lease_s > 0).then(|| Duration::from_secs(u64::from(lease_s))),
                };
                return Ok((mapping, lease));
            }
            Err(err) => {
                match err.code {
                    Some(725) if lease_s != 0 => lease_s = 0,
                    Some(718) if attempt + 1 < PORT_ATTEMPTS => external_port = random_high_port(),
                    _ => return Err(refused(err.to_string(), Some(external_ip))),
                }
                last_error = Some(err);
            }
        }
    }
    Err(refused(
        last_error.map_or_else(|| "no answer".to_owned(), |err| err.to_string()),
        Some(external_ip),
    ))
}

async fn discover(
    ssdp: SocketAddrV4,
    local: Ipv4Addr,
    deadline: Instant,
) -> Result<String, Failure> {
    let socket = UdpSocket::bind((local, 0)).await.map_err(|err| {
        debug!(error = %err, "SSDP socket");
        Failure::NoResponse
    })?;
    if ssdp.ip().is_multicast() {
        let _ = socket.set_multicast_ttl_v4(2);
    }
    let request = search_request(ssdp);
    let mut buf = [0u8; 2048];
    let mut sent = 0;
    let mut resend_at = Instant::now();
    loop {
        if sent < 2 && Instant::now() >= resend_at {
            if let Err(err) = socket.send_to(request.as_bytes(), ssdp).await {
                debug!(error = %err, "could not send the SSDP search");
                return Err(Failure::NoResponse);
            }
            sent += 1;
            resend_at = Instant::now() + Duration::from_millis(150);
        }
        let until = if sent < 2 {
            deadline.min(resend_at)
        } else {
            deadline
        };
        match tokio::time::timeout_at(until, socket.recv_from(&mut buf)).await {
            Ok(Ok((n, from))) => {
                let text = String::from_utf8_lossy(&buf[..n]);
                if let Some(location) = location_from_response(&text) {
                    debug!(%from, %location, "UPnP gateway");
                    return Ok(location);
                }
            }
            Ok(Err(err)) => {
                debug!(error = %err, "SSDP");
                return Err(Failure::NoResponse);
            }
            Err(_) if Instant::now() >= deadline => return Err(Failure::NoResponse),
            Err(_) => {}
        }
    }
}
