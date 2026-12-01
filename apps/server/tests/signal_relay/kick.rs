use coroom_transport::crypto::Identity;
use coroom_transport::proto::signal::{ErrorCode, HOST_PEER_ID, SignalMessage};
use coroom_transport::{Endpoint, EndpointOptions, ServerTrust, SignalClient, TransportError};

use crate::support::{TIMEOUT, TOKEN, client, next, room, start_server};

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn wrong_token_and_unknown_room_are_rejected() {
    let server = start_server().await;
    let identity = Identity::generate().expect("identity");
    let endpoint = Endpoint::bind(
        &identity,
        Some("127.0.0.1:0".parse().expect("address")),
        EndpointOptions::default(),
    )
    .expect("endpoint");
    let result = SignalClient::connect(&server.url, "other", &endpoint, &server.trust).await;
    assert!(
        matches!(
            result,
            Err(TransportError::Rejected {
                code: ErrorCode::Unauthorized,
                ..
            })
        ),
        "{result:?}"
    );
    let wrong = ServerTrust::Fingerprint("00".repeat(32));
    assert!(
        SignalClient::connect(&server.url, TOKEN, &endpoint, &wrong)
            .await
            .is_err()
    );

    let mut guest = client(&server).await;
    guest
        .signal
        .send(&SignalMessage::JoinRoom {
            code: "ABCDEF".to_owned(),
            identity_pk: guest.identity.public_key(),
            key_package: Vec::new(),
        })
        .await
        .expect("JoinRoom");
    assert!(matches!(
        next(&mut guest).await,
        SignalMessage::Error {
            code: ErrorCode::RoomNotFound,
            ..
        }
    ));
    server.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_host_can_kick_a_guest() {
    let server = start_server().await;
    let mut host = client(&server).await;
    let mut guest = client(&server).await;
    let (_, _, _, guest_id) = room(&mut host, &mut guest).await;

    guest
        .signal
        .send(&SignalMessage::Kick {
            peer_id: HOST_PEER_ID,
        })
        .await
        .expect("Kick");
    assert!(matches!(
        next(&mut guest).await,
        SignalMessage::Error {
            code: ErrorCode::BadRequest,
            ..
        }
    ));

    host.signal
        .send(&SignalMessage::Kick { peer_id: guest_id })
        .await
        .expect("Kick");
    assert_eq!(
        next(&mut host).await,
        SignalMessage::PeerLeft { peer_id: guest_id }
    );
    assert!(matches!(
        next(&mut guest).await,
        SignalMessage::Error {
            code: ErrorCode::Kicked,
            ..
        }
    ));
    let end = tokio::time::timeout(TIMEOUT, guest.signal.next_event()).await;
    assert!(
        matches!(end, Ok(Ok(None)) | Ok(Err(_))),
        "the session must end: {end:?}"
    );
    server.stop().await;
}
