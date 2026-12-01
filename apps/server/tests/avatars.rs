mod common;

#[path = "avatars/profile.rs"]
mod profile;
#[path = "avatars/room.rs"]
mod room;
#[path = "avatars/support.rs"]
mod support;

use common::start;
use support::{Account, api_code, png};

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn avatars_are_validated_served_versioned_and_removed() {
    let server = start(|_| {}).await;
    let admin = server.admin().await;
    let ana = Account::new(&server, &admin, "ana").await;
    let bea = Account::new(&server, &admin, "bea").await;
    let carla = Account::new(&server, &admin, "carla").await;
    let dani = Account::new(&server, &admin, "dani").await;
    assert_eq!(ana.session.user.avatar, None);
    assert_eq!(ana.api.avatar(ana.id()).await.expect("no avatar"), None);

    profile::invalid_uploads_are_rejected(&server, &ana, &dani).await;
    profile::befriend(&ana, &bea).await;
    let (_bea_endpoint, mut bea_signal) = server.signal(&bea.identity, &bea.session.token).await;
    let version = profile::first_upload(&server, &ana, &bea, &carla, &mut bea_signal).await;
    let version_2 = profile::second_upload(&server, &ana, &carla, &mut bea_signal, version).await;

    let (_ana_endpoint, mut ana_signal) = server.signal(&ana.identity, &ana.session.token).await;
    let (_carla_endpoint, mut carla_signal) =
        server.signal(&carla.identity, &carla.session.token).await;
    room::room_members_see_each_other(&ana, &carla, &mut ana_signal, &mut carla_signal, version_2)
        .await;
    room::removal_is_announced(&ana, &bea, &carla, &mut bea_signal, &mut carla_signal).await;
    room::moderation_removes_and_hides(&admin, &ana, &carla, &dani, &mut ana_signal).await;

    server.stop().await;
}

#[tokio::test]
async fn avatar_changes_have_a_cap_per_minute() {
    let server = start(|_| {}).await;
    let admin = server.admin().await;
    let ana = Account::new(&server, &admin, "ana").await;
    let bea = Account::new(&server, &admin, "bea").await;
    let mut accepted = 0;
    let mut last = None;
    for seed in 0..64u8 {
        match ana.api.set_avatar(png(32, seed)).await {
            Ok(user) => {
                accepted += 1;
                last = user.avatar;
            }
            Err(err) => {
                assert_eq!(
                    api_code::<()>(Err(err)),
                    (429, "too_many_requests".to_owned())
                );
                break;
            }
        }
    }
    assert!(accepted > 0 && accepted < 64, "{accepted} changes accepted");
    assert_eq!(ana.api.me().await.expect("/me").user.avatar, last);
    assert_eq!(
        api_code(ana.api.delete_avatar().await),
        (429, "too_many_requests".to_owned())
    );
    bea.api.set_avatar(png(32, 1)).await.expect("bea can");
    server.stop().await;
}
