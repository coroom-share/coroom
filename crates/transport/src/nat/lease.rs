use std::net::{Ipv4Addr, SocketAddrV4};
use std::time::Duration;

use super::{MappingOutcome, MappingProtocol, pmp, upnp};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Failure {
    NoResponse,
    Refused {
        protocol: MappingProtocol,
        error: String,
        external: Option<Ipv4Addr>,
    },
}

#[derive(Debug, Clone)]
pub(crate) enum Lease {
    Pcp {
        gateway: SocketAddrV4,
        client: Ipv4Addr,
        nonce: [u8; 12],
        internal: u16,
        external: SocketAddrV4,
    },
    NatPmp {
        gateway: SocketAddrV4,
        internal: u16,
        external: u16,
    },
    Upnp {
        control: upnp::Control,
        client: Ipv4Addr,
        internal: u16,
        external: u16,
        lease_s: u32,
    },
}

impl Lease {
    pub(super) async fn renew(&self, lifetime: Duration) -> Result<Option<Duration>, String> {
        match self {
            Lease::Pcp { .. } | Lease::NatPmp { .. } => pmp::renew(self, lifetime).await,
            Lease::Upnp { .. } => upnp::renew(self, lifetime).await,
        }
    }

    pub(super) fn delete_blocking(&self) {
        match self {
            Lease::Pcp { .. } | Lease::NatPmp { .. } => pmp::delete_blocking(self),
            Lease::Upnp { .. } => upnp::delete_blocking(self),
        }
    }
}

pub(super) fn lifetime_secs(lifetime: Duration) -> u32 {
    u32::try_from(lifetime.as_secs()).unwrap_or(u32::MAX)
}

pub(super) fn combine(failures: impl Iterator<Item = Failure>) -> MappingOutcome {
    let refused: Vec<(MappingProtocol, String, Option<Ipv4Addr>)> = failures
        .filter_map(|failure| match failure {
            Failure::Refused {
                protocol,
                error,
                external,
            } => Some((protocol, error, external)),
            Failure::NoResponse => None,
        })
        .collect();
    if refused.is_empty() {
        return MappingOutcome::NoResponse;
    }
    if let Some((protocol, error, Some(external))) = refused
        .iter()
        .find(|(_, _, external)| external.is_some())
        .cloned()
    {
        return MappingOutcome::ExternalOnly {
            external,
            protocol,
            error,
        };
    }
    MappingOutcome::Refused(
        refused
            .into_iter()
            .map(|(protocol, error, _)| format!("{protocol}: {error}"))
            .collect::<Vec<_>>()
            .join("; "),
    )
}

#[cfg(test)]
mod tests;
