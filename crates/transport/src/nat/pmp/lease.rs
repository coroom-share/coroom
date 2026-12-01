use std::net::{Ipv4Addr, SocketAddrV4, UdpSocket as StdUdpSocket};
use std::time::Duration;

use tokio::net::UdpSocket;

use super::{
    BLOCKING_TIMEOUT, FIRST_RETRY, NatPmpResponse, natpmp_map_request, natpmp_result_text,
    parse_natpmp, parse_pcp_map, pcp_map_request, pcp_result_text,
};
use crate::nat::Lease;
use crate::nat::lease::lifetime_secs;

pub(crate) async fn renew(lease: &Lease, lifetime: Duration) -> Result<Option<Duration>, String> {
    let lifetime_s = lifetime_secs(lifetime);
    let (gateway, request): (SocketAddrV4, Vec<u8>) = match lease {
        Lease::Pcp {
            gateway,
            client,
            nonce,
            internal,
            external,
        } => (
            *gateway,
            pcp_map_request(*client, nonce, *internal, *external, lifetime_s).to_vec(),
        ),
        Lease::NatPmp {
            gateway,
            internal,
            external,
        } => (
            *gateway,
            natpmp_map_request(*internal, *external, lifetime_s).to_vec(),
        ),
        Lease::Upnp { .. } => return Err("neither PCP nor NAT-PMP".to_owned()),
    };
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))
        .await
        .map_err(|err| err.to_string())?;
    socket
        .connect(gateway)
        .await
        .map_err(|err| err.to_string())?;
    let mut buf = [0u8; 128];
    let mut wait = FIRST_RETRY;
    for _ in 0..4 {
        socket.send(&request).await.map_err(|err| err.to_string())?;
        match tokio::time::timeout(wait, socket.recv(&mut buf)).await {
            Ok(Ok(n)) => return renewed(lease, &buf[..n]),
            Ok(Err(err)) => return Err(err.to_string()),
            Err(_) => wait *= 2,
        }
    }
    Err("no answer to the renewal".to_owned())
}

fn renewed(lease: &Lease, bytes: &[u8]) -> Result<Option<Duration>, String> {
    let lifetime_s = match lease {
        Lease::Pcp { .. } => {
            let reply = parse_pcp_map(bytes)?;
            if reply.result != 0 {
                return Err(pcp_result_text(reply.result).to_owned());
            }
            reply.lifetime_s
        }
        _ => match parse_natpmp(bytes)? {
            NatPmpResponse::Map {
                result: 0,
                lifetime_s,
                ..
            } => lifetime_s,
            NatPmpResponse::Map { result, .. }
            | NatPmpResponse::External { result, .. }
            | NatPmpResponse::Error { result } => {
                return Err(natpmp_result_text(result).to_owned());
            }
        },
    };
    Ok(Some(Duration::from_secs(u64::from(lifetime_s))))
}

pub(crate) fn delete_blocking(lease: &Lease) {
    let (gateway, request): (SocketAddrV4, Vec<u8>) = match lease {
        Lease::Pcp {
            gateway,
            client,
            nonce,
            internal,
            ..
        } => (
            *gateway,
            pcp_map_request(
                *client,
                nonce,
                *internal,
                SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, 0),
                0,
            )
            .to_vec(),
        ),
        Lease::NatPmp {
            gateway, internal, ..
        } => (*gateway, natpmp_map_request(*internal, 0, 0).to_vec()),
        Lease::Upnp { .. } => return,
    };
    let Ok(socket) = StdUdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)) else {
        return;
    };
    let _ = socket.set_read_timeout(Some(BLOCKING_TIMEOUT));
    if socket.connect(gateway).is_err() {
        return;
    }
    let mut buf = [0u8; 128];
    for _ in 0..2 {
        if socket.send(&request).is_err() || socket.recv(&mut buf).is_ok() {
            return;
        }
    }
}
