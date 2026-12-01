use std::collections::VecDeque;
use std::net::SocketAddr;
use std::sync::atomic::Ordering;
use std::time::Duration;

use coroom_transport::crypto::{SafetyNumber, sha256_fingerprint};
use coroom_transport::nat::MappingReport;
use coroom_transport::proto::signal::{HOST_PEER_ID, SignalMessage};
use coroom_transport::signal::SignalClient;
use coroom_transport::{Endpoint, PublicKey, TransportError};
use tokio::sync::oneshot;
use tracing::debug;

use super::super::host::signal_error;
use super::super::{Core, REPLY_TIMEOUT, RemoteConfig, SessionEvent, advertised_candidates, lock};
use super::join_failure::{refused, unreachable};
use super::{JoinFailure, network};
use crate::SessionError;

const SIGNAL_RETRIES: [Duration; 3] = [
    Duration::from_millis(500),
    Duration::from_secs(1),
    Duration::from_secs(2),
];

pub(super) async fn connect_signal(
    config: &RemoteConfig,
    endpoint: &Endpoint,
) -> Result<SignalClient, SessionError> {
    let mut retries = SIGNAL_RETRIES.iter();
    loop {
        let attempt = tokio::time::timeout(
            REPLY_TIMEOUT,
            SignalClient::connect(&config.server_url, &config.token, endpoint, &config.trust),
        )
        .await
        .map_err(|_| SessionError::Join(JoinFailure::ServerSilent))?;
        match attempt {
            Err(err @ TransportError::Rejected { .. }) => return Err(signal_error(err)),
            Err(err) if err.is_certificate_rejected() => return Err(unreachable(err)),
            Err(err) => match retries.next() {
                Some(wait) => {
                    debug!(error = %err, "signaling: retrying");
                    tokio::time::sleep(*wait).await;
                }
                None => return Err(unreachable(err)),
            },
            Ok(client) => return Ok(client),
        }
    }
}

pub(super) async fn join(
    core: &Core,
    signal: &mut SignalClient,
    code: String,
    key_package: Vec<u8>,
) -> Result<(PublicKey, VecDeque<SignalMessage>), SessionError> {
    let own = core.identity.public_key();
    signal
        .send(&SignalMessage::JoinRoom {
            code,
            identity_pk: own,
            key_package,
        })
        .await
        .map_err(network("signaling"))?;
    let mut backlog = VecDeque::new();
    let (host_pk, host_name, host_user, host_avatar) = loop {
        let message = tokio::time::timeout(REPLY_TIMEOUT, signal.next_event())
            .await
            .map_err(|_| SessionError::Join(JoinFailure::ServerSilent))?
            .map_err(network("signaling"))?;
        match message {
            Some(SignalMessage::Joined {
                host_pk,
                host_name,
                host_user,
                host_avatar,
                your_peer_id,
                ..
            }) => {
                lock(&core.chat).add_own_guest(your_peer_id);
                core.own_peer_id.store(your_peer_id, Ordering::Release);
                break (host_pk, host_name, host_user, host_avatar);
            }
            Some(SignalMessage::Error { code, message }) => {
                return Err(refused(code, message));
            }
            Some(other) => backlog.push_back(other),
            None => return Err(SessionError::Network("the server closed signaling".into())),
        }
    };
    let safety_number = SafetyNumber::between(&own, &host_pk);
    let host_fingerprint = sha256_fingerprint(&host_pk);
    {
        let mut link = lock(&core.link);
        link.safety_number = Some(safety_number);
        link.host_fingerprint = host_fingerprint.clone();
        link.host_name = host_name.clone();
        link.host_user = host_user;
        link.host_avatar = host_avatar;
    }
    core.joined_once.store(true, Ordering::Release);
    core.emit(SessionEvent::Joined {
        host_name,
        host_fingerprint,
        safety_number,
    });
    Ok((host_pk, backlog))
}

pub(super) async fn announce_candidates(
    config: &RemoteConfig,
    endpoint: &Endpoint,
    signal: &SignalClient,
    mut mapping: Option<oneshot::Receiver<MappingReport>>,
) -> Result<(), SessionError> {
    let observed = signal.observed();
    let candidates = if config.force_relay {
        mapping = None;
        Vec::new()
    } else {
        advertised_candidates(config, endpoint, observed, None)
    };
    signal
        .send(&candidates_message(candidates.clone()))
        .await
        .map_err(network("signaling"))?;
    let Some(rx) = mapping else {
        return Ok(());
    };
    let (config, endpoint, signal) = (config.clone(), endpoint.clone(), signal.sender());
    tokio::spawn(async move {
        let Ok(report) = rx.await else {
            return;
        };
        let with_wan = advertised_candidates(&config, &endpoint, observed, Some(&report));
        if with_wan != candidates {
            debug!("the router opened the port: announcing the candidates again");
            let _ = signal.send(&candidates_message(with_wan)).await;
        }
    });
    Ok(())
}

fn candidates_message(addrs: Vec<SocketAddr>) -> SignalMessage {
    SignalMessage::Candidates {
        from_peer: 0,
        to_peer: HOST_PEER_ID,
        addrs,
    }
}
