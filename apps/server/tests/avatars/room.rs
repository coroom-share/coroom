use coroom_transport::SignalClient;
use coroom_transport::api::ApiClient;
use coroom_transport::proto::signal::SignalMessage;
use http::{Method, StatusCode};

use crate::common::next_matching;
use crate::support::{Account, call, png};

pub async fn room_members_see_each_other(
    ana: &Account,
    carla: &Account,
    ana_signal: &mut SignalClient,
    carla_signal: &mut SignalClient,
    version_2: u64,
) {
    carla
        .api
        .set_avatar(png(64, 9))
        .await
        .expect("carla's avatar");
    let carla_version = carla.api.me().await.expect("/me").user.avatar;
    ana_signal
        .send(&SignalMessage::CreateRoom {
            identity_pk: ana.identity.public_key(),
            name: "Room".to_owned(),
        })
        .await
        .expect("CreateRoom");
    let code = next_matching(ana_signal, |message| match message {
        SignalMessage::RoomCreated { code } => Some(code),
        _ => None,
    })
    .await;
    carla_signal
        .send(&SignalMessage::JoinRoom {
            code,
            identity_pk: carla.identity.public_key(),
            key_package: Vec::new(),
        })
        .await
        .expect("JoinRoom");
    let host_avatar = next_matching(carla_signal, |message| match message {
        SignalMessage::Joined { host_avatar, .. } => Some(host_avatar),
        _ => None,
    })
    .await;
    assert_eq!(host_avatar, Some(version_2));
    let guest_avatar = next_matching(ana_signal, |message| match message {
        SignalMessage::PeerJoined { avatar, .. } => Some(avatar),
        _ => None,
    })
    .await;
    assert_eq!(guest_avatar, carla_version);
    let carla_new = carla
        .api
        .set_avatar(png(48, 5))
        .await
        .expect("another avatar for carla")
        .avatar;
    assert_ne!(carla_new, carla_version);
    let seen = next_matching(ana_signal, |message| match message {
        SignalMessage::Avatar { user, avatar } if user == carla.id() => Some(avatar),
        _ => None,
    })
    .await;
    assert_eq!(seen, carla_new);
}

pub async fn removal_is_announced(
    ana: &Account,
    bea: &Account,
    carla: &Account,
    bea_signal: &mut SignalClient,
    carla_signal: &mut SignalClient,
) {
    assert_eq!(ana.api.delete_avatar().await.expect("remove").avatar, None);
    assert_eq!(carla.api.avatar(ana.id()).await.expect("download"), None);
    let seen = next_matching(bea_signal, |message| match message {
        SignalMessage::Avatar { user, avatar } if user == ana.id() => Some(avatar),
        _ => None,
    })
    .await;
    assert_eq!(seen, None);
    assert_eq!(
        bea.api.friends().await.expect("friends").friends[0].avatar,
        None
    );
    next_matching(carla_signal, |message| match message {
        SignalMessage::Avatar { user, avatar: None } if user == ana.id() => Some(()),
        _ => None,
    })
    .await;
    assert_eq!(
        ana.api.delete_avatar().await.expect("remove again").avatar,
        None
    );
}

pub async fn moderation_removes_and_hides(
    admin: &ApiClient,
    ana: &Account,
    carla: &Account,
    dani: &Account,
    ana_signal: &mut SignalClient,
) {
    let (status, removed) = call(
        admin,
        Method::DELETE,
        &format!("/admin/users/{}/avatar", carla.id()),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(removed["avatar"], serde_json::Value::Null);
    assert_eq!(ana.api.avatar(carla.id()).await.expect("download"), None);
    let seen = next_matching(ana_signal, |message| match message {
        SignalMessage::Avatar { user, avatar: None } if user == carla.id() => Some(()),
        _ => None,
    })
    .await;
    assert_eq!(seen, ());
    let dani_version = dani
        .api
        .set_avatar(png(32, 7))
        .await
        .expect("avatar")
        .avatar;
    assert!(dani_version.is_some());
    let (status, _) = call(
        admin,
        Method::PATCH,
        &format!("/admin/users/{}", dani.id()),
        Some(serde_json::json!({ "disabled": true })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(ana.api.avatar(dani.id()).await.expect("download"), None);
}
