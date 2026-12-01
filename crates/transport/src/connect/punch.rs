use std::net::SocketAddr;
use std::time::Duration;

use tokio::sync::mpsc;
use tracing::debug;

use super::settle::{candidate_reports, close_late_incoming};
use super::{
    ATTEMPT_STAGGER, CandidateOutcome, Connector, DirectAttempt, ExtraCandidates, PREFER_GRACE,
    RELAY_GRACE, order_candidates,
};
use crate::quic::{Path, PeerConnection};
use crate::tls::PublicKey;

impl Connector {
    pub async fn try_direct_with(
        &self,
        peer: PublicKey,
        candidates: &[SocketAddr],
        relay: Option<SocketAddr>,
        mut extra: Option<ExtraCandidates>,
    ) -> DirectAttempt {
        let endpoint = &self.endpoint;
        let mut incoming = endpoint.incoming_from(peer);
        let we_prefer_outgoing = endpoint.public_key() < peer;

        let mut ordered = order_candidates(candidates);
        let (tx, mut outgoing) = mpsc::unbounded_channel();
        let (result_tx, mut results) = mpsc::unbounded_channel::<(usize, CandidateOutcome)>();
        let spawn_attempt = |i: usize, addr: SocketAddr, stagger: Duration, timeout: Duration| {
            let endpoint = endpoint.clone();
            let tx = tx.clone();
            let result_tx = result_tx.clone();
            tokio::spawn(async move {
                tokio::time::sleep(stagger).await;
                match tokio::time::timeout(timeout, endpoint.connect_peer(addr, peer)).await {
                    Ok(Ok(connection)) => {
                        let _ = result_tx.send((i, CandidateOutcome::Duplicate));
                        let _ = tx.send(connection);
                    }
                    Ok(Err(err)) => {
                        debug!(%addr, error = %err, "candidate failed");
                        let _ = result_tx.send((i, CandidateOutcome::Failed(err.to_string())));
                    }
                    Err(_) => {
                        debug!(%addr, "candidate without response");
                        let _ = result_tx.send((i, CandidateOutcome::NoResponse));
                    }
                }
            })
        };
        let mut attempts: Vec<_> = ordered
            .iter()
            .copied()
            .enumerate()
            .map(|(i, addr)| spawn_attempt(i, addr, ATTEMPT_STAGGER * i as u32, self.timeout))
            .collect();
        if let Some(relay) = relay {
            attempts.push(spawn_attempt(
                usize::MAX,
                relay,
                Duration::ZERO,
                self.timeout + RELAY_GRACE,
            ));
        }
        let relay_only = ordered.is_empty() && extra.is_none();

        let mut deadline = tokio::time::Instant::now() + self.timeout;
        let mut relay_grace = relay.is_some();
        let mut held: Option<PeerConnection> = None;
        let mut relayed: [Option<PeerConnection>; 2] = [None, None];
        let mut duplicates = Vec::new();
        let chosen = loop {
            let (connection, ours) = tokio::select! {
                Some(connection) = incoming.recv() => (connection, false),
                Some(connection) = outgoing.recv() => (connection, true),
                more = recv_extra(&mut extra) => {
                    let Some(more) = more else {
                        extra = None;
                        continue;
                    };
                    let new: Vec<SocketAddr> = order_candidates(&more)
                        .into_iter()
                        .filter(|addr| !ordered.contains(addr))
                        .collect();
                    for (j, addr) in new.into_iter().enumerate() {
                        debug!(%addr, "late candidate");
                        ordered.push(addr);
                        let stagger = ATTEMPT_STAGGER * j as u32;
                        attempts.push(spawn_attempt(ordered.len() - 1, addr, stagger, self.timeout));
                    }
                    continue;
                }
                () = tokio::time::sleep_until(deadline) => {
                    if held.is_some() {
                        break held.take();
                    }
                    let [preferred, other] = &mut relayed;
                    if let Some(connection) = preferred.take().or_else(|| other.take()) {
                        break Some(connection);
                    }
                    if relay_grace {
                        relay_grace = false;
                        deadline = tokio::time::Instant::now() + RELAY_GRACE;
                        continue;
                    }
                    break None;
                }
            };
            let preferred = ours == we_prefer_outgoing;
            if connection.path() == Path::Relayed && !relay_only {
                let slot = &mut relayed[usize::from(!preferred)];
                duplicates.extend(slot.replace(connection));
                if relayed[0].is_some() && !relay_grace && held.is_none() {
                    break relayed[0].take();
                }
                continue;
            }
            if preferred {
                duplicates.extend(held.take());
                break Some(connection);
            }
            if held.is_none() {
                held = Some(connection);
                deadline = deadline.min(tokio::time::Instant::now() + PREFER_GRACE);
            } else {
                duplicates.push(connection);
            }
        };
        drop(tx);
        drop(result_tx);
        for attempt in attempts {
            attempt.abort();
        }
        let reports = candidate_reports(&ordered, &mut results, chosen.as_ref());
        duplicates.extend(relayed.into_iter().flatten());
        while let Ok(connection) = outgoing.try_recv() {
            duplicates.push(connection);
        }
        for connection in duplicates {
            connection.close("duplicate connection");
        }
        close_late_incoming(endpoint.clone(), incoming, peer, chosen.as_ref());
        DirectAttempt {
            connection: chosen,
            candidates: reports,
        }
    }
}

async fn recv_extra(extra: &mut Option<ExtraCandidates>) -> Option<Vec<SocketAddr>> {
    match extra {
        Some(extra) => extra.recv().await,
        None => std::future::pending().await,
    }
}
