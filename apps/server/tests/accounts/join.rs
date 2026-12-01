use coroom_transport::proto::signal::{Activity, ErrorCode, SignalMessage};

use coroom_transport::api::ApiClient;

use crate::common::{next_matching, start};
use crate::{befriend, create_room, next_error, send, wait_presence};

async fn activity_of(api: &ApiClient) -> Activity {
    api.friends().await.expect("friends").friends[0].activity
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn friends_can_ask_to_join_an_open_room() {
    let server = start(|_| {}).await;
    let admin = server.admin().await;
    let (ana_id, ana) = server.user(&admin, "ana").await;
    let (bea_id, bea) = server.user(&admin, "bea").await;
    let (carla_id, carla) = server.user(&admin, "carla").await;
    let ana_api = server.api_with(&ana.token);
    let bea_api = server.api_with(&bea.token);
    let ana_user = ana.user.id;
    let bea_user = bea.user.id;
    befriend(&ana_api, &bea_api, "bea").await;

    let (_ana_endpoint, mut ana_signal) = server.signal(&ana_id, &ana.token).await;
    let (_bea_endpoint, mut bea_signal) = server.signal(&bea_id, &bea.token).await;
    let (_carla_endpoint, mut carla_signal) = server.signal(&carla_id, &carla.token).await;
    wait_presence(&mut bea_signal, ana_user, true).await;

    let join_request = || SignalMessage::JoinRequest { to_user: ana_user };
    send(&bea_signal, join_request()).await;
    assert_eq!(next_error(&mut bea_signal).await, ErrorCode::RoomNotFound);
    assert_eq!(activity_of(&bea_api).await, Activity::Idle);

    let code = create_room(&mut ana_signal, &ana_id, "Room").await;
    let activity = next_matching(&mut bea_signal, |message| match message {
        SignalMessage::Activity { user, activity } if user == ana_user => Some(activity),
        _ => None,
    })
    .await;
    assert_eq!(activity, Activity::Hosting);
    assert_eq!(activity_of(&bea_api).await, Activity::Hosting);

    send(&carla_signal, join_request()).await;
    assert_eq!(next_error(&mut carla_signal).await, ErrorCode::NotFriend);

    send(&bea_signal, join_request()).await;
    let requested = next_matching(&mut ana_signal, |message| match message {
        SignalMessage::JoinRequested {
            from_user,
            from_name,
        } => Some((from_user, from_name)),
        _ => None,
    })
    .await;
    assert_eq!(requested, (bea_user, "bea (test)".to_owned()));
    send(&bea_signal, join_request()).await;
    assert_eq!(next_error(&mut bea_signal).await, ErrorCode::BadRequest);

    let decline_bea = || SignalMessage::JoinDecline { to_user: bea_user };
    send(&ana_signal, decline_bea()).await;
    let declined = next_matching(&mut bea_signal, |message| match message {
        SignalMessage::JoinDeclined {
            from_user,
            from_name,
        } => Some((from_user, from_name)),
        _ => None,
    })
    .await;
    assert_eq!(declined, (ana_user, "ana (test)".to_owned()));
    send(&ana_signal, decline_bea()).await;
    assert_eq!(next_error(&mut ana_signal).await, ErrorCode::BadRequest);
    send(
        &bea_signal,
        SignalMessage::JoinDecline { to_user: ana_user },
    )
    .await;
    assert_eq!(next_error(&mut bea_signal).await, ErrorCode::BadRequest);

    send(&bea_signal, join_request()).await;
    next_matching(&mut ana_signal, |message| match message {
        SignalMessage::JoinRequested { from_user, .. } if from_user == bea_user => Some(()),
        _ => None,
    })
    .await;
    let invite = SignalMessage::Invite {
        to_user: bea_user,
        code: code.clone(),
    };
    send(&ana_signal, invite).await;
    let invited = next_matching(&mut bea_signal, |message| match message {
        SignalMessage::Invited {
            from_user, code, ..
        } if from_user == ana_user => Some(code),
        _ => None,
    })
    .await;
    assert_eq!(invited, code);
    let join = SignalMessage::JoinRoom {
        code,
        identity_pk: bea_id.public_key(),
        key_package: Vec::new(),
    };
    send(&bea_signal, join).await;
    next_matching(&mut bea_signal, |message| match message {
        SignalMessage::Joined { .. } => Some(()),
        _ => None,
    })
    .await;
    let activity = next_matching(&mut ana_signal, |message| match message {
        SignalMessage::Activity { user, activity } if user == bea_user => Some(activity),
        _ => None,
    })
    .await;
    assert_eq!(activity, Activity::Playing);
    assert_eq!(activity_of(&ana_api).await, Activity::Playing);
    drop(ana_signal);
    wait_presence(&mut bea_signal, ana_user, false).await;
    let (_ana_endpoint, mut ana_signal) = server.signal(&ana_id, &ana.token).await;
    wait_presence(&mut ana_signal, bea_user, true).await;
    assert_eq!(activity_of(&bea_api).await, Activity::Idle);
    assert_eq!(activity_of(&ana_api).await, Activity::Idle);
    server.stop().await;
}
