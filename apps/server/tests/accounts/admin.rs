use coroom_transport::crypto::Identity;
use coroom_transport::proto::api::UpdateUser;
use coroom_transport::proto::signal::ErrorCode;
use coroom_transport::{SignalClient, TransportError};
use http::Method;
use serde_json::json;

use crate::common::{ADMIN, PASSWORD, start};
use crate::{api_code, befriend, raw, wait_closed};

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn signaling_rejects_tokens_of_another_device() {
    let server = start(|_| {}).await;
    let admin = server.admin().await;
    let (_, ana) = server.user(&admin, "ana").await;
    let other = Identity::generate().expect("identity");
    let endpoint = coroom_transport::Endpoint::bind(
        &other,
        Some("127.0.0.1:0".parse().expect("address")),
        coroom_transport::EndpointOptions::default(),
    )
    .expect("endpoint");
    let rejected = |result: Result<SignalClient, TransportError>| match result {
        Err(TransportError::Rejected {
            code: ErrorCode::Unauthorized,
            message,
        }) => message,
        other => panic!("expected Unauthorized: {other:?}"),
    };
    let message =
        rejected(SignalClient::connect(&server.url, &ana.token, &endpoint, &server.trust).await);
    assert!(message.contains("device"), "{message}");
    let web = server
        .api()
        .admin_login(ADMIN, PASSWORD)
        .await
        .expect("web login");
    rejected(SignalClient::connect(&server.url, &web.token, &endpoint, &server.trust).await);
    rejected(SignalClient::connect(&server.url, "change-me", &endpoint, &server.trust).await);

    let (ana_id, ana2) = server.login("ana").await;
    let (_ana_endpoint, mut signal) = server.signal(&ana_id, &ana2.token).await;
    let update = UpdateUser {
        disabled: Some(true),
        ..UpdateUser::default()
    };
    let (status, user) = raw(
        &admin,
        Method::PATCH,
        &format!("/admin/users/{}", ana2.user.id),
        serde_json::to_value(&update).expect("JSON"),
    )
    .await;
    assert_eq!((status, user["disabled"].clone()), (200, json!(true)));
    assert_eq!(
        wait_closed(&mut signal).await,
        Some(ErrorCode::Unauthorized)
    );
    assert_eq!(
        api_code(server.api().admin_login("ana", PASSWORD).await),
        (401, "invalid_credentials".to_owned())
    );
    server.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_admin_deletes_an_account_for_good() {
    let server = start(|_| {}).await;
    let admin = server.admin().await;
    let (ana_id, ana) = server.user(&admin, "ana").await;
    let (_, bea) = server.user(&admin, "bea").await;
    let ana_api = server.api_with(&ana.token);
    let bea_api = server.api_with(&bea.token);
    befriend(&ana_api, &bea_api, "bea").await;
    let (_ana_endpoint, mut signal) = server.signal(&ana_id, &ana.token).await;

    let ana_path = format!("/admin/users/{}", ana.user.id);
    let (status, _) = raw(&admin, Method::DELETE, &ana_path, json!({})).await;
    assert_eq!(status, 200);
    assert_eq!(
        wait_closed(&mut signal).await,
        Some(ErrorCode::Unauthorized)
    );
    assert_eq!(
        api_code(ana_api.me().await).0,
        401,
        "the session is no longer valid"
    );
    assert_eq!(
        api_code(server.api().admin_login("ana", PASSWORD).await),
        (401, "invalid_credentials".to_owned())
    );
    assert!(
        bea_api.friends().await.expect("friends").friends.is_empty(),
        "no longer among the friends"
    );
    let (_, users) = raw(&admin, Method::GET, "/admin/users", json!({})).await;
    assert!(
        !users["users"]
            .as_array()
            .expect("users")
            .iter()
            .any(|user| user["username"] == "ana"),
        "{users}"
    );
    server.user(&admin, "ana").await;
    let (status, _) = raw(&admin, Method::DELETE, &ana_path, json!({})).await;
    assert_eq!(status, 404);
    let me = admin.me().await.expect("me").user.id;
    let own_path = format!("/admin/users/{me}");
    let (status, own) = raw(&admin, Method::DELETE, &own_path, json!({})).await;
    assert_eq!(status, 400, "{own}");
    server.stop().await;
}
