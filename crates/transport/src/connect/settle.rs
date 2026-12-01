use std::net::SocketAddr;

use tokio::sync::mpsc;

use super::{CandidateOutcome, CandidateReport, PUNCH_TIMEOUT, candidate_class};
use crate::quic::{Endpoint, Path, PeerConnection, canonical};
use crate::tls::PublicKey;

pub(super) fn candidate_reports(
    ordered: &[SocketAddr],
    results: &mut mpsc::UnboundedReceiver<(usize, CandidateOutcome)>,
    chosen: Option<&PeerConnection>,
) -> Vec<CandidateReport> {
    let mut reports: Vec<CandidateReport> = ordered
        .iter()
        .map(|&addr| CandidateReport {
            addr,
            class: candidate_class(addr),
            outcome: CandidateOutcome::Cancelled,
        })
        .collect();
    while let Ok((index, outcome)) = results.try_recv() {
        if let Some(report) = reports.get_mut(index) {
            report.outcome = outcome;
        }
    }
    if let Some(chosen) = chosen.filter(|c| c.path() == Path::Direct) {
        let remote = canonical(chosen.remote_address());
        let class = candidate_class(remote);
        let index = reports
            .iter()
            .position(|r| r.addr == remote)
            .or_else(|| reports.iter().position(|r| r.class == class));
        if let Some(report) = index.and_then(|index| reports.get_mut(index)) {
            report.outcome = CandidateOutcome::Connected;
        }
    }
    reports
}

pub(super) fn close_late_incoming(
    endpoint: Endpoint,
    mut incoming: mpsc::UnboundedReceiver<PeerConnection>,
    peer: PublicKey,
    chosen: Option<&PeerConnection>,
) {
    let chosen_id = chosen.map(|c| c.quinn().stable_id());
    tokio::spawn(async move {
        let linger = tokio::time::sleep(PUNCH_TIMEOUT);
        tokio::pin!(linger);
        loop {
            tokio::select! {
                Some(connection) = incoming.recv() => {
                    if Some(connection.quinn().stable_id()) != chosen_id {
                        connection.close("duplicate connection");
                    }
                }
                () = &mut linger => break,
            }
        }
        endpoint.forget(&peer);
    });
}
