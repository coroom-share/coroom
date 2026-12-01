use std::time::Duration;

use crate::common::{TIMEOUT, peer};
use coroom_transport::EndpointOptions;

#[tokio::test]
async fn a_wrong_server_identity_is_rejected() {
    let host = peer(EndpointOptions::default());
    let guest = peer(EndpointOptions::default());
    let impostor = peer(EndpointOptions::default());
    host.endpoint.admit(guest.identity.public_key());
    let result = tokio::time::timeout(
        TIMEOUT,
        guest.endpoint.connect_peer(
            host.endpoint.local_addr().expect("address"),
            impostor.identity.public_key(),
        ),
    )
    .await
    .expect("in time");
    assert!(result.is_err(), "an unexpected identity must be rejected");
}

#[tokio::test]
async fn a_client_that_is_not_admitted_is_rejected() {
    let host = peer(EndpointOptions::default());
    let stranger = peer(EndpointOptions::default());
    let result = tokio::time::timeout(
        TIMEOUT,
        stranger.endpoint.connect_peer(
            host.endpoint.local_addr().expect("address"),
            host.identity.public_key(),
        ),
    )
    .await
    .expect("in time");
    if let Ok(connection) = result {
        let closed = tokio::time::timeout(TIMEOUT, connection.closed()).await;
        assert!(closed.is_ok(), "the server must close the connection");
    }
    let accepted =
        tokio::time::timeout(Duration::from_millis(300), host.endpoint.accept_peer()).await;
    assert!(accepted.is_err());
}

#[tokio::test]
async fn revoked_peers_can_no_longer_connect() {
    let host = peer(EndpointOptions::default());
    let guest = peer(EndpointOptions::default());
    let key = guest.identity.public_key();
    host.endpoint.admit(key);
    host.endpoint.revoke(&key);
    let result = tokio::time::timeout(
        TIMEOUT,
        guest.endpoint.connect_peer(
            host.endpoint.local_addr().expect("address"),
            host.identity.public_key(),
        ),
    )
    .await
    .expect("in time");
    if let Ok(connection) = result {
        let closed = tokio::time::timeout(TIMEOUT, connection.closed()).await;
        assert!(closed.is_ok());
    }
}
