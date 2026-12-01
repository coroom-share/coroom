#[path = "../common/mod.rs"]
mod common;

mod admin;
mod friends;
mod health;
mod invitations;
mod join;
mod login;
mod quota;
mod requests;

use coroom_transport::api::ApiClient;
use coroom_transport::crypto::Identity;
use coroom_transport::proto::signal::{ErrorCode, SignalMessage};
use coroom_transport::{SignalClient, TransportError};
use http::Method;
use serde_json::Value;

use common::{TIMEOUT, next_matching};

fn api_code(result: Result<impl std::fmt::Debug, TransportError>) -> (u16, String) {
    match result {
        Err(TransportError::Api { status, code, .. }) => (status, code),
        other => panic!("expected an API error: {other:?}"),
    }
}

async fn raw(api: &ApiClient, method: Method, path: &str, body: Value) -> (u16, Value) {
    let response = api
        .raw(method, path, Some(serde_json::to_vec(&body).expect("JSON")))
        .await
        .expect("response");
    (
        response.status.as_u16(),
        serde_json::from_slice(&response.body).unwrap_or(Value::Null),
    )
}

async fn send(signal: &SignalClient, message: SignalMessage) {
    signal.send(&message).await.expect("signal message sent");
}

async fn next_error(signal: &mut SignalClient) -> ErrorCode {
    next_matching(signal, |message| match message {
        SignalMessage::Error { code, .. } => Some(code),
        _ => None,
    })
    .await
}

async fn wait_presence(signal: &mut SignalClient, of: u64, online: bool) {
    next_matching(signal, |message| match message {
        SignalMessage::Presence { user, online: now } if user == of && now == online => Some(()),
        _ => None,
    })
    .await;
}

async fn create_room(signal: &mut SignalClient, identity: &Identity, name: &str) -> String {
    send(
        signal,
        SignalMessage::CreateRoom {
            identity_pk: identity.public_key(),
            name: name.to_owned(),
        },
    )
    .await;
    next_matching(signal, |message| match message {
        SignalMessage::RoomCreated { code } => Some(code),
        _ => None,
    })
    .await
}

async fn befriend(from: &ApiClient, to: &ApiClient, to_name: &str) {
    from.add_friend(to_name).await.expect("friend request");
    let incoming = to.friends().await.expect("friends").incoming;
    to.accept_friend(incoming[0].id).await.expect("accept");
}

async fn wait_closed(signal: &mut SignalClient) -> Option<ErrorCode> {
    tokio::time::timeout(TIMEOUT, async {
        loop {
            match signal.next_event().await {
                Ok(Some(SignalMessage::Error { code, .. })) => break Some(code),
                Ok(Some(_)) => continue,
                _ => break None,
            }
        }
    })
    .await
    .expect("closed in time")
}
