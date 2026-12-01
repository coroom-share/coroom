use coroom_transport::TransportError;
use coroom_transport::proto::signal::SignalMessage;

use crate::common::{next_matching, start};

#[tokio::test]
async fn friend_requests_reach_the_recipient_live() {
    let server = start(|_| {}).await;
    let admin = server.admin().await;
    let (_ana_id, ana) = server.user(&admin, "ana").await;
    let (bea_id, bea) = server.user(&admin, "bea").await;
    let ana_api = server.api_with(&ana.token);
    let bea_api = server.api_with(&bea.token);
    let (_bea_endpoint, mut bea_signal) = server.signal(&bea_id, &bea.token).await;
    ana_api.add_friend("bea").await.expect("request");
    let requested = next_matching(&mut bea_signal, |message| match message {
        SignalMessage::FriendRequested {
            from_user,
            from_name,
        } => Some((from_user, from_name)),
        _ => None,
    })
    .await;
    assert_eq!(requested, (ana.user.id, "ana (test)".to_owned()));
    let (_carla_id, carla) = server.user(&admin, "carla").await;
    let again = ana_api.add_friend("bea").await.expect("repeated");
    assert!(!again.accepted);
    server
        .api_with(&carla.token)
        .add_friend("bea")
        .await
        .expect("request from carla");
    let requested = next_matching(&mut bea_signal, |message| match message {
        SignalMessage::FriendRequested { from_user, .. } => Some(from_user),
        _ => None,
    })
    .await;
    assert_eq!(requested, carla.user.id);
    let result = bea_api.add_friend("ana").await.expect("request");
    assert!(result.accepted);
}

#[tokio::test]
async fn friend_requests_have_a_cap_per_minute() {
    let server = start(|_| {}).await;
    let admin = server.admin().await;
    let (_ana_id, ana) = server.user(&admin, "ana").await;
    let (_bea_id, bea) = server.user(&admin, "bea").await;
    let ana_api = server.api_with(&ana.token);
    let mut answered = 0;
    let limited = loop {
        match ana_api.add_friend(&format!("nobody{answered}")).await {
            Err(TransportError::Api { status: 404, .. }) => answered += 1,
            Err(TransportError::Api { status, code, .. }) => break (status, code),
            other => panic!("unexpected response: {other:?}"),
        }
        assert!(answered < 64, "no cap");
    };
    assert!(answered > 0);
    assert_eq!(limited, (429, "too_many_requests".to_owned()));
    assert!(matches!(
        ana_api.add_friend("bea").await,
        Err(TransportError::Api { status: 429, .. })
    ));
    let result = server
        .api_with(&bea.token)
        .add_friend("ana")
        .await
        .expect("bea can");
    assert!(!result.accepted);
}
