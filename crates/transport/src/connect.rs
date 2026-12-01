use std::net::SocketAddr;
use std::time::Duration;

use tokio::sync::mpsc;

use crate::relay::RelayParams;

mod candidates;
mod connector;
mod punch;
mod report;
mod settle;

pub use candidates::{candidate_class, local_candidates, order_candidates};
pub use connector::Connector;
pub use report::{CandidateClass, CandidateOutcome, CandidateReport, DirectAttempt, Established};

pub use crate::socket::virtual_addr;

pub const PUNCH_TIMEOUT: Duration = Duration::from_secs(3);
pub const PREFER_GRACE: Duration = Duration::from_millis(250);
const ATTEMPT_STAGGER: Duration = Duration::from_millis(10);
pub const RELAY_GRACE: Duration = Duration::from_secs(5);

pub type ExtraCandidates = mpsc::UnboundedReceiver<Vec<SocketAddr>>;

#[derive(Debug, Clone)]
pub struct RelayInfo {
    pub addr: SocketAddr,
    pub token: Vec<u8>,
    pub max_kbps: u32,
}

impl RelayInfo {
    pub fn params(&self) -> RelayParams {
        RelayParams {
            addr: self.addr,
            token: self.token.clone(),
        }
    }
}

#[cfg(test)]
mod tests;
