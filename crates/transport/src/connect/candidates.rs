use std::collections::HashSet;
use std::net::{IpAddr, SocketAddr};

use super::CandidateClass;
use crate::TransportError;
use crate::quic::{Endpoint, canonical};

pub(super) fn is_link_local(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => v4.is_link_local(),
        IpAddr::V6(v6) => (v6.segments()[0] & 0xffc0) == 0xfe80,
    }
}

fn is_carrier_nat(ip: IpAddr) -> bool {
    matches!(ip, IpAddr::V4(v4) if v4.octets()[0] == 100 && (v4.octets()[1] & 0xc0) == 64)
}

pub(super) fn is_private(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            v4.is_private() || v4.is_loopback() || v4.is_link_local() || is_carrier_nat(ip)
        }
        IpAddr::V6(v6) => {
            v6.is_loopback() || is_link_local(ip) || (v6.segments()[0] & 0xfe00) == 0xfc00
        }
    }
}

pub fn local_candidates(endpoint: &Endpoint) -> Result<Vec<SocketAddr>, TransportError> {
    let local = endpoint.local_addr()?;
    if !local.ip().is_unspecified() {
        return Ok(vec![canonical(local)]);
    }
    let port = local.port();
    let dual_stack = local.is_ipv6();
    let mut out: Vec<SocketAddr> = if_addrs::get_if_addrs()?
        .into_iter()
        .map(|iface| iface.ip())
        .filter(|ip| !ip.is_loopback() && !ip.is_unspecified() && !ip.is_multicast())
        .filter(|ip| !is_link_local(*ip))
        .filter(|ip| dual_stack || ip.is_ipv4())
        .map(|ip| SocketAddr::new(ip, port))
        .collect();
    out.sort();
    out.dedup();
    Ok(out)
}

pub fn candidate_class(addr: SocketAddr) -> CandidateClass {
    match addr.ip() {
        IpAddr::V6(_) if !is_private(addr.ip()) => CandidateClass::Ipv6Global,
        ip @ IpAddr::V4(_) if is_carrier_nat(ip) => CandidateClass::CarrierNat,
        IpAddr::V4(_) if !is_private(addr.ip()) => CandidateClass::Ipv4Public,
        _ => CandidateClass::Private,
    }
}

pub fn order_candidates(candidates: &[SocketAddr]) -> Vec<SocketAddr> {
    let mut ordered: Vec<SocketAddr> = candidates.iter().map(|addr| canonical(*addr)).collect();
    ordered.sort_by_key(|addr| candidate_class(*addr) as u8);
    let mut seen = HashSet::new();
    ordered.retain(|addr| seen.insert(*addr));
    ordered
}
