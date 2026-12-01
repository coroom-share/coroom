#[cfg(test)]
mod tests;

use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;

use coroom_transport::Endpoint;
use coroom_transport::crypto::hpke::PairwiseSecret;
use coroom_transport::crypto::sha256_fingerprint;
use coroom_transport::nat::{Mapper, MappingReport, PortMapping};
use tokio::sync::oneshot;
use tokio::task::JoinHandle;

use super::{Core, RemoteConfig, SessionEvent, lock};

pub fn input_key_check(secret: &PairwiseSecret) -> String {
    let mut data = b"coroom input key check".to_vec();
    data.extend_from_slice(secret.as_slice());
    let mut check = sha256_fingerprint(&data);
    check.truncate(16);
    check
}

pub(crate) fn advertised_candidates(
    config: &RemoteConfig,
    endpoint: &Endpoint,
    observed: SocketAddr,
    mapping: Option<&MappingReport>,
) -> Vec<SocketAddr> {
    if let Some(list) = &config.advertise_candidates {
        return list.clone();
    }
    let mut out = coroom_transport::connect::local_candidates(endpoint).unwrap_or_default();
    out.push(observed);
    out.extend(mapping.and_then(|report| wan_candidate(config, report)));
    out.sort();
    out.dedup();
    out
}

fn wan_candidate(config: &RemoteConfig, report: &MappingReport) -> Option<SocketAddr> {
    if let Some(mapping) = report.mapping() {
        return Some(SocketAddr::V4(mapping.external));
    }
    let external = report.external_ip()?;
    let port = config
        .bind
        .map(|bind| bind.port())
        .filter(|port| *port != 0)?;
    Some(SocketAddr::new(IpAddr::V4(external), port))
}

pub(crate) fn start_port_mapping(
    config: &RemoteConfig,
    endpoint: &Endpoint,
) -> Option<JoinHandle<PortMapping>> {
    if !config.port_mapping || config.force_relay {
        return None;
    }
    let port = endpoint.local_addr().ok()?.port();
    let mapper = Mapper::new();
    Some(tokio::spawn(async move { mapper.map(port).await }))
}

pub(crate) fn watch_port_mapping(
    core: &Arc<Core>,
    task: Option<JoinHandle<PortMapping>>,
) -> Option<oneshot::Receiver<MappingReport>> {
    let task = task?;
    let (tx, rx) = oneshot::channel();
    let core = Arc::clone(core);
    tokio::spawn(async move {
        if let Ok(mapping) = task.await {
            let _ = tx.send(store_port_mapping(&core, mapping));
        }
    });
    Some(rx)
}

pub(crate) async fn mapping_report(
    rx: &mut Option<oneshot::Receiver<MappingReport>>,
) -> Option<MappingReport> {
    match rx {
        Some(rx) => rx.await.ok(),
        None => std::future::pending().await,
    }
}

fn store_port_mapping(core: &Arc<Core>, mapping: PortMapping) -> MappingReport {
    let report = mapping.report().clone();
    core.emit(SessionEvent::PortMapping {
        report: report.clone(),
    });
    *lock(&core.port_mapping) = Some(mapping);
    report
}
