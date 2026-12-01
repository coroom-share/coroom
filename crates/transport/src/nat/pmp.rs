use std::time::Duration;

mod client;
mod lease;
mod natpmp;
mod pcp;
mod reply;

pub(super) use client::{external, map};
pub(super) use lease::{delete_blocking, renew};
pub use natpmp::{
    NATPMP_EXTERNAL_REQUEST, NatPmpResponse, natpmp_map_request, natpmp_result_text, parse_natpmp,
};
pub use pcp::{
    PCP_OP_MAP, PCP_VERSION, PcpMapResponse, parse_pcp_map, pcp_map_request, pcp_result_text,
};

const FIRST_RETRY: Duration = Duration::from_millis(250);
const BLOCKING_TIMEOUT: Duration = Duration::from_secs(1);

#[cfg(test)]
mod tests;
