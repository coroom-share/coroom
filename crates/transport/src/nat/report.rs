use std::fmt;
use std::net::{Ipv4Addr, SocketAddrV4};
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MappingProtocol {
    Pcp,
    NatPmp,
    Upnp,
}

impl fmt::Display for MappingProtocol {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            MappingProtocol::Pcp => "PCP",
            MappingProtocol::NatPmp => "NAT-PMP",
            MappingProtocol::Upnp => "UPnP",
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mapping {
    pub external: SocketAddrV4,
    pub protocol: MappingProtocol,
    pub lifetime: Option<Duration>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MappingOutcome {
    Mapped(Mapping),
    ExternalOnly {
        external: Ipv4Addr,
        protocol: MappingProtocol,
        error: String,
    },
    NoGateway(String),
    NoResponse,
    Refused(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MappingReport {
    pub gateway: Option<Ipv4Addr>,
    pub internal: Option<SocketAddrV4>,
    pub outcome: MappingOutcome,
}

impl MappingReport {
    pub fn mapping(&self) -> Option<&Mapping> {
        match &self.outcome {
            MappingOutcome::Mapped(mapping) => Some(mapping),
            _ => None,
        }
    }

    pub fn external_ip(&self) -> Option<Ipv4Addr> {
        match &self.outcome {
            MappingOutcome::Mapped(mapping) => Some(*mapping.external.ip()),
            MappingOutcome::ExternalOnly { external, .. } => Some(*external),
            _ => None,
        }
    }
}

fn lifetime_text(lifetime: Option<Duration>) -> String {
    match lifetime.map(|lifetime| lifetime.as_secs()) {
        None => "permanent".to_owned(),
        Some(secs) if secs >= 3600 => format!("{} h", secs / 3600),
        Some(secs) if secs >= 60 => format!("{} min", secs / 60),
        Some(secs) => format!("{secs} s"),
    }
}

impl fmt::Display for MappingReport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let port = self.internal.map_or(0, |addr| addr.port());
        let gateway = self
            .gateway
            .map_or_else(|| "unknown".to_owned(), |ip| ip.to_string());
        match &self.outcome {
            MappingOutcome::Mapped(mapping) => write!(
                f,
                "UDP port {port} opened on router {gateway} via {}: {} ({})",
                mapping.protocol,
                mapping.external,
                lifetime_text(mapping.lifetime)
            ),
            MappingOutcome::ExternalOnly {
                external,
                protocol,
                error,
            } => write!(
                f,
                "router {gateway} ({protocol}) did not open UDP port {port}: {error}; its external address is {external}"
            ),
            MappingOutcome::NoGateway(error) => write!(f, "no IPv4 gateway: {error}"),
            MappingOutcome::NoResponse => write!(
                f,
                "router {gateway} did not answer UPnP, NAT-PMP or PCP (disabled or unsupported)"
            ),
            MappingOutcome::Refused(error) => {
                write!(f, "router {gateway} did not open UDP port {port}: {error}")
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RouterInspection {
    pub gateway: Result<Ipv4Addr, String>,
    pub answers: Vec<(MappingProtocol, Ipv4Addr)>,
}

impl fmt::Display for RouterInspection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let gateway = match &self.gateway {
            Ok(gateway) => gateway,
            Err(error) => return write!(f, "no IPv4 gateway: {error}"),
        };
        if self.answers.is_empty() {
            return write!(
                f,
                "router {gateway} did not answer UPnP or NAT-PMP (disabled or unsupported)"
            );
        }
        let answers = self
            .answers
            .iter()
            .map(|(protocol, external)| format!("{protocol} (external address {external})"))
            .collect::<Vec<_>>()
            .join(", ");
        write!(
            f,
            "router {gateway} answers {answers}; no port was opened: the room opens it when it opens"
        )
    }
}
