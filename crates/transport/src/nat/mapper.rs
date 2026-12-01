use std::net::{Ipv4Addr, SocketAddrV4};
use std::time::Duration;

use tokio::time::Instant;
use tracing::debug;

use super::lease::combine;
use super::{
    Failure, GATEWAY_PORT, MAPPING_LIFETIME, MAPPING_TIMEOUT, MappingOutcome, MappingProtocol,
    MappingReport, PortMapping, RouterInspection, SSDP_MULTICAST, gateway, pmp, upnp,
};

async fn blocking<T: Send + 'static>(
    read: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    match tokio::runtime::Handle::try_current() {
        Ok(_) => tokio::task::spawn_blocking(read)
            .await
            .unwrap_or_else(|err| Err(format!("the system read failed: {err}"))),
        Err(_) => read(),
    }
}

#[derive(Debug, Clone)]
pub struct Mapper {
    gateway: Option<SocketAddrV4>,
    ssdp: SocketAddrV4,
    lifetime: Duration,
    timeout: Duration,
}

impl Default for Mapper {
    fn default() -> Self {
        Self::new()
    }
}

impl Mapper {
    pub fn new() -> Self {
        Self {
            gateway: None,
            ssdp: SSDP_MULTICAST,
            lifetime: MAPPING_LIFETIME,
            timeout: MAPPING_TIMEOUT,
        }
    }

    pub fn with_gateway(mut self, gateway: SocketAddrV4) -> Self {
        self.gateway = Some(gateway);
        self
    }

    pub fn with_ssdp(mut self, ssdp: SocketAddrV4) -> Self {
        self.ssdp = ssdp;
        self
    }

    pub fn with_lifetime(mut self, lifetime: Duration) -> Self {
        self.lifetime = lifetime;
        self
    }

    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    async fn gateway(&self) -> Result<SocketAddrV4, String> {
        match self.gateway {
            Some(gateway) => Ok(gateway),
            None => blocking(gateway::default_gateway)
                .await
                .map(|ip| SocketAddrV4::new(ip, GATEWAY_PORT)),
        }
    }

    pub async fn inspect(&self) -> RouterInspection {
        let deadline = Instant::now() + self.timeout;
        let gateway = match self.gateway().await {
            Ok(gateway) => gateway,
            Err(error) => {
                return RouterInspection {
                    gateway: Err(error),
                    answers: Vec::new(),
                };
            }
        };
        let gateway_ip = *gateway.ip();
        let local = blocking(move || gateway::local_ip_towards(gateway_ip)).await;
        let ssdp = self.ssdp;
        let upnp = async move { upnp::external(ssdp, local.ok()?, deadline).await.ok() };
        let (pmp, upnp) = tokio::join!(pmp::external(gateway, deadline), upnp);
        let answers = [
            (MappingProtocol::NatPmp, pmp),
            (MappingProtocol::Upnp, upnp),
        ]
        .into_iter()
        .filter_map(|(protocol, external)| Some((protocol, external?)))
        .collect();
        RouterInspection {
            gateway: Ok(gateway_ip),
            answers,
        }
    }

    pub async fn map(&self, internal_port: u16) -> PortMapping {
        let deadline = Instant::now() + self.timeout;
        let gateway = match self.gateway().await {
            Ok(gateway) => gateway,
            Err(error) => return unmapped(None, MappingOutcome::NoGateway(error)),
        };
        let gateway_ip = *gateway.ip();
        let local_ip = match blocking(move || gateway::local_ip_towards(gateway_ip)).await {
            Ok(ip) => ip,
            Err(error) => {
                return unmapped(Some(gateway_ip), MappingOutcome::NoGateway(error));
            }
        };
        let internal = SocketAddrV4::new(local_ip, internal_port);
        let report = |outcome| MappingReport {
            gateway: Some(gateway_ip),
            internal: Some(internal),
            outcome,
        };

        let pmp = pmp::map(gateway, internal, self.lifetime, deadline);
        let upnp = upnp::map(self.ssdp, internal, self.lifetime, deadline);
        tokio::pin!(pmp);
        tokio::pin!(upnp);
        let mut pmp_failure: Option<Failure> = None;
        let mut upnp_failure: Option<Failure> = None;
        let granted = loop {
            tokio::select! {
                result = &mut pmp, if pmp_failure.is_none() => match result {
                    Ok(granted) => break Some(granted),
                    Err(failure) => pmp_failure = Some(failure),
                },
                result = &mut upnp, if upnp_failure.is_none() => match result {
                    Ok(granted) => break Some(granted),
                    Err(failure) => upnp_failure = Some(failure),
                },
            }
            if pmp_failure.is_some() && upnp_failure.is_some() {
                break None;
            }
        };
        match granted {
            Some((mapping, lease)) => {
                debug!(%mapping.external, protocol = %mapping.protocol, "port opened on the router");
                PortMapping::granted(
                    report(MappingOutcome::Mapped(mapping)),
                    lease,
                    self.lifetime,
                )
            }
            None => {
                let failures = [pmp_failure, upnp_failure].into_iter().flatten();
                PortMapping::unmapped(report(combine(failures)))
            }
        }
    }
}

fn unmapped(gateway: Option<Ipv4Addr>, outcome: MappingOutcome) -> PortMapping {
    PortMapping::unmapped(MappingReport {
        gateway,
        internal: None,
        outcome,
    })
}
