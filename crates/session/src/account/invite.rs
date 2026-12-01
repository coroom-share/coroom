use std::time::Duration;

use coroom_transport::proto::signal::{ErrorCode, SignalMessage};
use coroom_transport::{Endpoint, EndpointOptions, SignalClient};

use super::{AccountStorage, ServerOptions, friend_id, session};

pub fn invite(
    storage: &dyn AccountStorage,
    options: &ServerOptions,
    name: &str,
    code: &str,
) -> Result<String, String> {
    let session = session(storage, options)?;
    let user = friend_id(&session, name)?;
    let (identity, _) = storage.load_identity()?;
    let code = code.trim().to_ascii_uppercase();
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()
        .map_err(|err| format!("could not start the network: {err}"))?;
    runtime.block_on(async {
        let endpoint = Endpoint::bind(&identity, None, EndpointOptions::default())
            .map_err(|err| err.to_string())?;
        let mut signal = SignalClient::connect(
            &session.credentials.server,
            &session.credentials.token,
            &endpoint,
            &session.trust,
        )
        .await
        .map_err(|err| err.to_string())?;
        signal
            .send(&SignalMessage::Invite {
                to_user: user,
                code: code.clone(),
            })
            .await
            .map_err(|err| err.to_string())?;
        let reply = loop {
            match tokio::time::timeout(Duration::from_secs(2), signal.next_event()).await {
                Ok(Ok(Some(SignalMessage::Error { code, message }))) => {
                    break Some((code, message));
                }
                Ok(Ok(Some(_))) => continue,
                _ => break None,
            }
        };
        signal.close();
        endpoint.close();
        match reply {
            Some((ErrorCode::UserOffline, message) | (ErrorCode::NotFriend, message)) => {
                Err(message)
            }
            Some((_, message)) => Err(message),
            None => Ok(format!("Invitation to room {code} sent to {name}.")),
        }
    })
}
