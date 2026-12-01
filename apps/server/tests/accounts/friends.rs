use coroom_transport::proto::signal::{ErrorCode, SignalMessage};

use crate::common::{next, next_matching, start};
use crate::{api_code, create_room, next_error, send, wait_presence};

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn friends_see_each_other_and_only_friends_can_be_invited() {
    let server = start(|_| {}).await;
    let admin = server.admin().await;
    let (ana_id, ana) = server.user(&admin, "ana").await;
    let (bea_id, bea) = server.user(&admin, "bea").await;
    let (_, carla) = server.user(&admin, "carla").await;
    let ana_api = server.api_with(&ana.token);
    let bea_api = server.api_with(&bea.token);

    let requested = ana_api.add_friend("BEA").await.expect("request");
    assert!(!requested.accepted);
    assert_eq!(
        api_code(ana_api.add_friend("nobody").await),
        (404, "user_not_found".to_owned())
    );
    assert_eq!(
        api_code(ana_api.add_friend("ana").await),
        (400, "bad_request".to_owned())
    );
    let incoming = bea_api.friends().await.expect("friends").incoming;
    assert_eq!(incoming.len(), 1);
    assert_eq!(incoming[0].user.username, "ana");
    let outgoing = ana_api.friends().await.expect("friends").outgoing;
    assert_eq!(outgoing[0].user.username, "bea");
    let accepted = bea_api.accept_friend(incoming[0].id).await.expect("accept");
    assert!(accepted.accepted);
    let list = ana_api.friends().await.expect("friends");
    assert_eq!(list.friends.len(), 1);
    assert!(!list.friends[0].online, "bea is not connected");

    let (_ana_endpoint, mut ana_signal) = server.signal(&ana_id, &ana.token).await;
    let (_bea_endpoint, mut bea_signal) = server.signal(&bea_id, &bea.token).await;
    let bea_user = bea.user.id;
    let ana_user = ana.user.id;
    wait_presence(&mut ana_signal, bea_user, true).await;
    wait_presence(&mut bea_signal, ana_user, true).await;
    assert!(ana_api.friends().await.expect("friends").friends[0].online);

    send(
        &ana_signal,
        SignalMessage::CreateRoom {
            identity_pk: bea_id.public_key(),
            name: "Room".to_owned(),
        },
    )
    .await;
    assert!(matches!(
        next(&mut ana_signal).await,
        SignalMessage::Error {
            code: ErrorCode::BadRequest,
            ..
        }
    ));
    let code = create_room(&mut ana_signal, &ana_id, "Room").await;
    let invite = |to_user: u64| SignalMessage::Invite {
        to_user,
        code: code.clone(),
    };
    send(&ana_signal, invite(bea_user)).await;
    let invited = next_matching(&mut bea_signal, |message| match message {
        SignalMessage::Invited {
            from_user,
            from_name,
            code,
        } => Some((from_user, from_name, code)),
        _ => None,
    })
    .await;
    assert_eq!(invited, (ana_user, "ana (test)".to_owned(), code.clone()));

    send(&ana_signal, invite(carla.user.id)).await;
    assert_eq!(next_error(&mut ana_signal).await, ErrorCode::NotFriend);

    send(
        &bea_signal,
        SignalMessage::JoinRoom {
            code: code.clone(),
            identity_pk: bea_id.public_key(),
            key_package: Vec::new(),
        },
    )
    .await;
    let joined = next_matching(&mut bea_signal, |message| match message {
        SignalMessage::Joined {
            host_user,
            host_name,
            ..
        } => Some((host_user, host_name)),
        _ => None,
    })
    .await;
    assert_eq!(joined, (ana_user, "ana (test)".to_owned()));
    let peer = next_matching(&mut ana_signal, |message| match message {
        SignalMessage::PeerJoined { user, name, .. } => Some((user, name)),
        _ => None,
    })
    .await;
    assert_eq!(peer, (bea_user, "bea (test)".to_owned()));

    ana_api.remove_friend(bea_user).await.expect("remove");
    assert!(ana_api.friends().await.expect("friends").friends.is_empty());
    assert_eq!(
        api_code(ana_api.remove_friend(bea_user).await),
        (404, "not_friends".to_owned())
    );
    send(&ana_signal, invite(bea_user)).await;
    assert_eq!(next_error(&mut ana_signal).await, ErrorCode::NotFriend);
    server.stop().await;
}
