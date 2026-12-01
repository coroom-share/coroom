use std::time::Duration;

mod gateway;
mod lease;
mod mapper;
mod pmp;
mod port_mapping;
mod report;
mod upnp;

pub use gateway::{DefaultRoute, default_gateway, default_route, set_default_route};
pub use mapper::Mapper;
pub use pmp::{
    NATPMP_EXTERNAL_REQUEST, NatPmpResponse, PCP_OP_MAP, PCP_VERSION, PcpMapResponse,
    natpmp_map_request, parse_natpmp, parse_pcp_map, pcp_map_request,
};
pub use port_mapping::{PortMapping, wait_for_deletions};
pub use report::{Mapping, MappingOutcome, MappingProtocol, MappingReport, RouterInspection};
pub use upnp::{SSDP_MULTICAST, location_from_response, search_request, xml_text};

use lease::{Failure, Lease};

pub const GATEWAY_PORT: u16 = 5351;
pub const MAPPING_LIFETIME: Duration = Duration::from_secs(7200);
pub const MAPPING_TIMEOUT: Duration = Duration::from_millis(2000);
