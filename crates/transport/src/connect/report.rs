use std::fmt;
use std::net::SocketAddr;

use crate::quic::{Path, PeerConnection};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CandidateClass {
    Ipv6Global,
    Ipv4Public,
    CarrierNat,
    Private,
}

impl fmt::Display for CandidateClass {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            CandidateClass::Ipv6Global => "global IPv6",
            CandidateClass::Ipv4Public => "public IPv4",
            CandidateClass::CarrierNat => "carrier IPv4 (CGNAT)",
            CandidateClass::Private => "local network",
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CandidateOutcome {
    Connected,
    Duplicate,
    Failed(String),
    NoResponse,
    Cancelled,
}

impl fmt::Display for CandidateOutcome {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CandidateOutcome::Connected => f.write_str("connected"),
            CandidateOutcome::Duplicate => f.write_str("answered, another was chosen"),
            CandidateOutcome::Failed(err) => write!(f, "failed: {err}"),
            CandidateOutcome::NoResponse => f.write_str("no response"),
            CandidateOutcome::Cancelled => f.write_str("not tried"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CandidateReport {
    pub addr: SocketAddr,
    pub class: CandidateClass,
    pub outcome: CandidateOutcome,
}

impl fmt::Display for CandidateReport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ({}): {}", self.addr, self.class, self.outcome)
    }
}

#[derive(Debug)]
pub struct DirectAttempt {
    pub connection: Option<PeerConnection>,
    pub candidates: Vec<CandidateReport>,
}

impl DirectAttempt {
    pub fn relay_reason(&self) -> String {
        if self.candidates.is_empty() {
            return "the other end announced no addresses".to_owned();
        }
        let failed = self
            .candidates
            .iter()
            .filter(|c| matches!(c.outcome, CandidateOutcome::Failed(_)))
            .count();
        let public = self.candidates.iter().any(|c| {
            matches!(
                c.class,
                CandidateClass::Ipv6Global | CandidateClass::Ipv4Public
            )
        });
        let carrier = self
            .candidates
            .iter()
            .any(|c| c.class == CandidateClass::CarrierNat);
        match (failed, public, carrier) {
            (0, false, false) => "only local network addresses and none answered".to_owned(),
            (0, _, true) => "no address answered, not even the router's opened behind the \
                             carrier NAT (CGNAT): the carrier does not pass traffic between its \
                             customers"
                .to_owned(),
            (0, true, false) => {
                "no address answered: the NAT of one of the two does not open (CGNAT)".to_owned()
            }
            _ => format!("{failed} of {} addresses failed", self.candidates.len()),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Established {
    pub connection: PeerConnection,
    pub path: Path,
    pub candidates: Vec<CandidateReport>,
    pub relay_reason: Option<String>,
}
