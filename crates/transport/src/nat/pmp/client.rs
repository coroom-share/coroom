use std::net::{Ipv4Addr, SocketAddrV4};
use std::time::Duration;

use tokio::net::UdpSocket;
use tokio::time::Instant;
use tracing::debug;

use super::reply::{Exchange, Mode, Step};
use super::{
    FIRST_RETRY, NATPMP_EXTERNAL_REQUEST, NatPmpResponse, natpmp_map_request, parse_natpmp,
    pcp_map_request,
};
use crate::nat::lease::lifetime_secs;
use crate::nat::{Failure, Lease, Mapping, MappingProtocol};

fn random_nonce() -> [u8; 12] {
    let mut nonce = [0u8; 12];
    if getrandom::fill(&mut nonce).is_err() {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        nonce[..8].copy_from_slice(&(now as u64).to_be_bytes());
    }
    nonce
}

pub(crate) async fn external(gateway: SocketAddrV4, deadline: Instant) -> Option<Ipv4Addr> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).await.ok()?;
    socket.connect(gateway).await.ok()?;
    let mut wait = FIRST_RETRY;
    let mut buf = [0u8; 64];
    loop {
        socket.send(&NATPMP_EXTERNAL_REQUEST).await.ok()?;
        let until = deadline.min(Instant::now() + wait);
        loop {
            match tokio::time::timeout_at(until, socket.recv(&mut buf)).await {
                Ok(Ok(n)) => {
                    if let Ok(NatPmpResponse::External { result: 0, ip }) = parse_natpmp(&buf[..n])
                    {
                        return Some(ip);
                    }
                }
                Ok(Err(_)) => return None,
                Err(_) => break,
            }
        }
        if Instant::now() >= deadline {
            return None;
        }
        wait *= 2;
    }
}

pub(crate) async fn map(
    gateway: SocketAddrV4,
    internal: SocketAddrV4,
    lifetime: Duration,
    deadline: Instant,
) -> Result<(Mapping, Lease), Failure> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))
        .await
        .map_err(socket_failure)?;
    socket.connect(gateway).await.map_err(socket_failure)?;
    let lifetime_s = lifetime_secs(lifetime);
    let unspecified = SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, 0);
    let mut exchange = Exchange::new(gateway, internal, random_nonce());
    let mut wait = FIRST_RETRY;
    let mut buf = [0u8; 128];
    loop {
        match exchange.mode {
            Mode::Pcp => {
                let request = pcp_map_request(
                    *internal.ip(),
                    &exchange.nonce,
                    internal.port(),
                    unspecified,
                    lifetime_s,
                );
                send(&socket, &request).await?;
            }
            Mode::NatPmp => {
                send(&socket, &NATPMP_EXTERNAL_REQUEST).await?;
                let request = natpmp_map_request(internal.port(), internal.port(), lifetime_s);
                send(&socket, &request).await?;
            }
        }
        let until = deadline.min(Instant::now() + wait);
        loop {
            let received = match tokio::time::timeout_at(until, socket.recv(&mut buf)).await {
                Ok(Ok(n)) => &buf[..n],
                Ok(Err(err)) => {
                    debug!(%gateway, error = %err, "the gateway rejects PCP/NAT-PMP");
                    return Err(Failure::NoResponse);
                }
                Err(_) => break,
            };
            match exchange.handle(received) {
                Step::Wait => {}
                Step::Switch => {
                    wait = FIRST_RETRY;
                    break;
                }
                Step::Done(result) => return result,
            }
        }
        if Instant::now() >= deadline {
            return Err(exchange.timed_out());
        }
        wait = (wait * 2).min(Duration::from_secs(2));
    }
}

fn socket_failure(err: std::io::Error) -> Failure {
    Failure::Refused {
        protocol: MappingProtocol::Pcp,
        error: format!("UDP socket: {err}"),
        external: None,
    }
}

async fn send(socket: &UdpSocket, bytes: &[u8]) -> Result<(), Failure> {
    socket.send(bytes).await.map(|_| ()).map_err(|err| {
        debug!(error = %err, "could not send to the gateway");
        Failure::NoResponse
    })
}
