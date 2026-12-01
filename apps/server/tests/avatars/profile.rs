use coroom_transport::SignalClient;
use coroom_transport::proto::api::{
    AVATAR_MAX_BYTES, AVATAR_SIDE_MAX, User, avatar_path, avatar_version,
};
use coroom_transport::proto::signal::SignalMessage;
use http::{Method, StatusCode};
use sha2::{Digest, Sha256};

use crate::common::{Running, next_matching};
use crate::support::{Account, api_code, png, put_raw};

pub async fn invalid_uploads_are_rejected(server: &Running, ana: &Account, dani: &Account) {
    let anonymous = server.api();
    let response = anonymous
        .raw(Method::GET, &avatar_path(ana.id()), None)
        .await
        .expect("response");
    assert_eq!(response.status, StatusCode::UNAUTHORIZED);
    assert_eq!(put_raw(&anonymous, png(64, 1)).await, 401);
    let mut big = png(64, 1);
    big.resize(128 * 1024, 0);
    assert_eq!(put_raw(&anonymous, big.clone()).await, 413);
    assert_eq!(put_raw(&server.api().tcp_only(), big).await, 413);

    assert_eq!(
        api_code(dani.api.set_avatar(b"not an image".to_vec()).await),
        (400, "invalid_avatar".to_owned())
    );
    assert_eq!(
        api_code(dani.api.set_avatar(png(8, 1)).await),
        (400, "invalid_avatar".to_owned()),
        "too small"
    );
    assert_eq!(
        api_code(dani.api.set_avatar(png(AVATAR_SIDE_MAX * 2, 1)).await),
        (400, "invalid_avatar".to_owned()),
        "too many pixels"
    );
    let mut truncated = png(64, 1);
    truncated.truncate(truncated.len() / 2);
    assert_eq!(
        api_code(dani.api.set_avatar(truncated).await),
        (400, "invalid_avatar".to_owned())
    );
    let mut huge = png(64, 1);
    huge.resize(AVATAR_MAX_BYTES + 1, 0);
    assert_eq!(put_raw(&ana.api, huge.clone()).await, 413);
    assert_eq!(
        put_raw(&server.api_with(&ana.session.token).tcp_only(), huge).await,
        413
    );
    assert_eq!(ana.api.me().await.expect("/me").user.avatar, None);
}

pub async fn befriend(ana: &Account, bea: &Account) {
    let request = ana.api.add_friend("bea").await.expect("request");
    assert!(!request.accepted);
    let incoming = bea.api.friends().await.expect("friends").incoming;
    bea.api.accept_friend(incoming[0].id).await.expect("accept");
}

pub async fn first_upload(
    server: &Running,
    ana: &Account,
    bea: &Account,
    carla: &Account,
    bea_signal: &mut SignalClient,
) -> u64 {
    let first: User = ana.api.set_avatar(png(128, 1)).await.expect("avatar");
    let version = first.avatar.expect("version");
    let stored = ana
        .api
        .avatar(ana.id())
        .await
        .expect("download")
        .expect("has an avatar");
    assert_eq!(avatar_version(&Sha256::digest(&stored).into()), version);
    assert!(stored.starts_with(b"\x89PNG\r\n\x1a\n"));
    assert_eq!(ana.api.me().await.expect("/me").user.avatar, Some(version));
    assert_eq!(
        carla.api.avatar(ana.id()).await.expect("download"),
        Some(stored.clone())
    );
    assert_eq!(
        server
            .api_with(&carla.session.token)
            .tcp_only()
            .avatar(ana.id())
            .await
            .expect("download over TCP"),
        Some(stored.clone())
    );
    let seen = next_matching(bea_signal, |message| match message {
        SignalMessage::Avatar { user, avatar } if user == ana.id() => Some(avatar),
        _ => None,
    })
    .await;
    assert_eq!(seen, Some(version));
    assert_eq!(
        bea.api.friends().await.expect("friends").friends[0].avatar,
        Some(version)
    );
    version
}

pub async fn second_upload(
    server: &Running,
    ana: &Account,
    carla: &Account,
    bea_signal: &mut SignalClient,
    version: u64,
) -> u64 {
    let etag = format!("\"{version:014x}\"");
    let conditional = server
        .api_with(&carla.session.token)
        .with_header("if-none-match", &etag)
        .expect("header");
    let response = conditional
        .raw(Method::GET, &avatar_path(ana.id()), None)
        .await
        .expect("response");
    assert_eq!(response.status, StatusCode::NOT_MODIFIED);
    assert!(response.body.is_empty());

    let second = ana.api.set_avatar(png(96, 2)).await.expect("avatar");
    let version_2 = second.avatar.expect("version");
    assert_ne!(version_2, version);
    let seen = next_matching(bea_signal, |message| match message {
        SignalMessage::Avatar { user, avatar } if user == ana.id() && avatar != Some(version) => {
            Some(avatar)
        }
        _ => None,
    })
    .await;
    assert_eq!(seen, Some(version_2));
    assert_eq!(
        ana.api.set_avatar(png(96, 2)).await.expect("avatar").avatar,
        Some(version_2),
        "same image, same version (and no notice: checked by the `None` further down)"
    );
    let response = conditional
        .raw(Method::GET, &avatar_path(ana.id()), None)
        .await
        .expect("response");
    assert_eq!(
        response.status,
        StatusCode::OK,
        "the old version is no longer valid"
    );
    version_2
}
