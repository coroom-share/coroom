use std::net::{Ipv4Addr, SocketAddrV4};
use std::time::Duration;

use tracing::debug;

use super::{
    NatPmpResponse, PCP_VERSION, natpmp_result_text, parse_natpmp, parse_pcp_map, pcp_result_text,
};
use crate::nat::{Failure, Lease, Mapping, MappingProtocol};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Mode {
    Pcp,
    NatPmp,
}

pub(super) enum Step {
    Wait,
    Switch,
    Done(Result<(Mapping, Lease), Failure>),
}

pub(super) struct Exchange {
    gateway: SocketAddrV4,
    internal: SocketAddrV4,
    pub(super) nonce: [u8; 12],
    pub(super) mode: Mode,
    external_ip: Option<Ipv4Addr>,
    natpmp_map: Option<(u16, u32)>,
}

impl Exchange {
    pub(super) fn new(gateway: SocketAddrV4, internal: SocketAddrV4, nonce: [u8; 12]) -> Self {
        Self {
            gateway,
            internal,
            nonce,
            mode: Mode::Pcp,
            external_ip: None,
            natpmp_map: None,
        }
    }

    pub(super) fn handle(&mut self, received: &[u8]) -> Step {
        let step = match received.first() {
            Some(&PCP_VERSION) => self.pcp(received),
            Some(0) => self.natpmp(received),
            _ => {
                debug!("unknown datagram from the gateway");
                Step::Wait
            }
        };
        let Step::Wait = step else { return step };
        let (Some(ip), Some((port, lifetime_s))) = (self.external_ip, self.natpmp_map) else {
            return Step::Wait;
        };
        let lease = Lease::NatPmp {
            gateway: self.gateway,
            internal: self.internal.port(),
            external: port,
        };
        let mapping = Mapping {
            external: SocketAddrV4::new(ip, port),
            protocol: MappingProtocol::NatPmp,
            lifetime: Some(Duration::from_secs(u64::from(lifetime_s))),
        };
        Step::Done(Ok((mapping, lease)))
    }

    fn pcp(&mut self, received: &[u8]) -> Step {
        match parse_pcp_map(received) {
            Ok(reply) if reply.nonce != self.nonce || reply.internal != self.internal.port() => {
                debug!("PCP response to another request");
                Step::Wait
            }
            Ok(reply) if reply.result == 0 => {
                let lease = Lease::Pcp {
                    gateway: self.gateway,
                    client: *self.internal.ip(),
                    nonce: self.nonce,
                    internal: self.internal.port(),
                    external: reply.external,
                };
                let mapping = Mapping {
                    external: reply.external,
                    protocol: MappingProtocol::Pcp,
                    lifetime: Some(Duration::from_secs(u64::from(reply.lifetime_s))),
                };
                Step::Done(Ok((mapping, lease)))
            }
            Ok(reply) if reply.result == 1 => {
                debug!("the router does not speak PCP 2; trying NAT-PMP");
                self.mode = Mode::NatPmp;
                Step::Switch
            }
            Ok(reply) => Step::Done(Err(Failure::Refused {
                protocol: MappingProtocol::Pcp,
                error: format!("{} (code {})", pcp_result_text(reply.result), reply.result),
                external: None,
            })),
            Err(err) => {
                debug!(error = %err, "invalid PCP response");
                Step::Wait
            }
        }
    }

    fn natpmp(&mut self, received: &[u8]) -> Step {
        match parse_natpmp(received) {
            Ok(NatPmpResponse::Error { result: 1 })
            | Ok(NatPmpResponse::External { result: 1, .. })
            | Ok(NatPmpResponse::Map { result: 1, .. })
                if self.mode == Mode::Pcp =>
            {
                debug!("the router only speaks NAT-PMP");
                self.mode = Mode::NatPmp;
                Step::Switch
            }
            Ok(NatPmpResponse::External { result: 0, ip }) => {
                self.external_ip = Some(ip);
                Step::Wait
            }
            Ok(NatPmpResponse::Map {
                result: 0,
                internal: port,
                external,
                lifetime_s,
            }) if port == self.internal.port() => {
                self.natpmp_map = Some((external, lifetime_s));
                Step::Wait
            }
            Ok(NatPmpResponse::External { result, .. })
            | Ok(NatPmpResponse::Map { result, .. })
            | Ok(NatPmpResponse::Error { result }) => Step::Done(Err(Failure::Refused {
                protocol: MappingProtocol::NatPmp,
                error: format!("{} (code {result})", natpmp_result_text(result)),
                external: self.external_ip,
            })),
            Err(err) => {
                debug!(error = %err, "invalid NAT-PMP response");
                Step::Wait
            }
        }
    }

    pub(super) fn timed_out(&self) -> Failure {
        match self.external_ip {
            Some(external) => Failure::Refused {
                protocol: MappingProtocol::NatPmp,
                error: "no answer to the mapping request".to_owned(),
                external: Some(external),
            },
            None => Failure::NoResponse,
        }
    }
}
