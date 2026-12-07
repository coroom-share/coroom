use std::sync::atomic::Ordering;

use coroom_transport::Endpoint;
use coroom_transport::connect::RelayInfo;
use coroom_transport::crypto::RoomGroup;
use coroom_transport::proto::signal::SignalMessage;
use coroom_transport::relay::RelayBinding;
use coroom_transport::signal::SignalClient;
use tracing::debug;

use super::{crypto, network, signal_error};
use crate::SessionError;
use crate::remote::RelayProblem;
use crate::remote::{Core, REPLY_TIMEOUT, RemoteConfig, SessionEvent, lock};

pub(super) async fn create_room(
    core: &Core,
    config: &RemoteConfig,
    endpoint: &Endpoint,
) -> Result<(SignalClient, String, Option<RelayInfo>), SessionError> {
    let mut signal = tokio::time::timeout(
        REPLY_TIMEOUT,
        SignalClient::connect(&config.server_url, &config.token, endpoint, &config.trust),
    )
    .await
    .map_err(|_| SessionError::Network("the server does not respond".to_owned()))?
    .map_err(signal_error)?;
    signal
        .send(&SignalMessage::CreateRoom {
            identity_pk: core.identity.public_key(),
            name: config.room_name.clone(),
        })
        .await
        .map_err(network("signalling"))?;
    let (mut code, mut relay) = (None, None);
    while code.is_none() || relay.is_none() {
        let message = tokio::time::timeout(REPLY_TIMEOUT, signal.next_event())
            .await
            .map_err(|_| {
                SessionError::Network("the server did not create the room in time".into())
            })?
            .map_err(network("signalling"))?;
        match message {
            Some(SignalMessage::RoomCreated { code: created }) => code = Some(created),
            Some(SignalMessage::RelayToken { token, max_kbps }) => {
                relay = Some(Some(RelayInfo {
                    addr: signal.server_addr(),
                    token,
                    max_kbps,
                }));
            }
            Some(SignalMessage::QuotaExceeded { message }) => {
                core.emit(SessionEvent::RelayUnavailable(RelayProblem::QuotaExceeded(
                    message,
                )));
                relay = Some(None);
            }
            Some(SignalMessage::RelayDisabled) => {
                core.emit(SessionEvent::RelayUnavailable(RelayProblem::Disabled));
                relay = Some(None);
            }
            Some(SignalMessage::Error { message, .. }) => {
                return Err(SessionError::Rejected(message));
            }
            Some(other) => debug!(?other, "unexpected message before creating the room"),
            None => {
                return Err(SessionError::Network(
                    "the server closed the signalling".into(),
                ));
            }
        }
    }
    let (Some(code), Some(relay)) = (code, relay) else {
        return Err(SessionError::Network("incomplete room".into()));
    };
    Ok((signal, code, relay))
}

pub(super) async fn bind_relay(
    core: &Core,
    endpoint: &Endpoint,
    relay: &Option<RelayInfo>,
) -> Option<RelayBinding> {
    let info = relay.as_ref()?;
    endpoint
        .bind_relay(info.params())
        .await
        .inspect_err(|err| {
            core.emit(SessionEvent::RelayUnavailable(RelayProblem::Unusable(
                err.to_string(),
            )));
        })
        .ok()
}

pub(super) fn create_group(core: &Core) -> Result<RoomGroup, SessionError> {
    let group = RoomGroup::create(&core.identity).map_err(crypto("MLS"))?;
    core.ring
        .set_own_leaf(group.own_leaf_index())
        .map_err(|err| SessionError::Crypto(err.to_string()))?;
    core.host_leaf
        .store(group.own_leaf_index(), Ordering::Release);
    core.install_epoch(group.epoch(), &group.media_keys().map_err(crypto("MLS"))?);
    lock(&core.chat)
        .install(group.chat_key().map_err(crypto("MLS"))?, true)
        .map_err(SessionError::Crypto)?;
    Ok(group)
}
