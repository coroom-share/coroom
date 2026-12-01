use coroom_transport::crypto::Identity;
use coroom_transport::proto::api::{
    CreateUser, LoginChallenge, LoginComplete, LoginRequest, challenge_message,
};
use coroom_transport::proto::hex;
use http::Method;
use serde_json::Value;

use crate::api_code;
use crate::common::{ADMIN, PASSWORD, start};

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_first_admin_is_created_once_from_setup() {
    let server = start(|_| {}).await;
    let api = server.api();
    assert!(api.setup_status().await.expect("status").needed);
    assert_eq!(
        api_code(api.setup(ADMIN, "short").await),
        (400, "bad_request".to_owned()),
        "password shorter than 12"
    );
    let admin = api.setup(ADMIN, PASSWORD).await.expect("first admin");
    assert!(admin.is_admin);
    assert_eq!(
        api_code(api.setup("other", PASSWORD).await),
        (409, "already_setup".to_owned())
    );
    assert!(!api.setup_status().await.expect("status").needed);

    let tcp = server.api().tcp_only();
    assert!(!tcp.setup_status().await.expect("status over TCP").needed);
    server.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn login_binds_the_device_only_with_a_valid_signature() {
    let server = start(|_| {}).await;
    let admin = server.admin().await;
    let (identity, token) = server.user(&admin, "ana").await;
    assert_eq!(token.user.username, "ana");
    let me = server.api_with(&token.token).me().await.expect("/me");
    assert_eq!(
        me.device.as_ref().map(|device| device.fingerprint.clone()),
        Some(identity.fingerprint())
    );
    assert_eq!(
        me.device.as_ref().map(|d| d.name.as_str()),
        Some("test device")
    );

    let api = server.api();
    let impostor = Identity::generate().expect("identity");
    let request = LoginRequest {
        username: "ana".to_owned(),
        password: PASSWORD.to_owned(),
        public_key: Some(hex::encode(&identity.public_key())),
        device_name: Some("stolen".to_owned()),
    };
    let challenge: LoginChallenge = api
        .json(Method::POST, "/auth/login", Some(&request))
        .await
        .expect("challenge");
    assert_eq!(challenge.server_host, "127.0.0.1");
    assert_eq!(challenge.expires_in, 60);
    let bytes = hex::decode(&challenge.challenge).expect("hex");
    let complete = |signature: Vec<u8>| LoginComplete {
        challenge_id: challenge.challenge_id.clone(),
        signature: hex::encode(&signature),
    };
    let forged = complete(
        impostor
            .sign(&challenge_message(&challenge.server_host, &bytes))
            .to_vec(),
    );
    let complete_path = "/auth/login/complete";
    assert_eq!(
        api_code(
            api.json::<Value>(Method::POST, complete_path, Some(&forged))
                .await
        ),
        (401, "invalid_signature".to_owned())
    );
    let good = complete(
        identity
            .sign(&challenge_message("127.0.0.1", &bytes))
            .to_vec(),
    );
    assert_eq!(
        api_code(
            api.json::<Value>(Method::POST, complete_path, Some(&good))
                .await
        ),
        (401, "challenge_expired".to_owned()),
        "a challenge is single use"
    );

    admin
        .create_user(&CreateUser {
            username: "bea".to_owned(),
            password: PASSWORD.to_owned(),
            display_name: None,
            is_admin: false,
        })
        .await
        .expect("bea");
    let bea = api
        .login("bea", PASSWORD, &identity, "same")
        .await
        .expect("the device signs in to bea");
    let me = server.api_with(&bea.token).me().await.expect("/me of bea");
    assert_eq!(
        me.device.map(|device| device.fingerprint),
        Some(identity.fingerprint())
    );
    assert!(
        server.api_with(&token.token).me().await.is_err(),
        "ana's session on that device ends"
    );
    let ana = api
        .login("ana", PASSWORD, &identity, "same")
        .await
        .expect("and back to ana");
    assert!(server.api_with(&ana.token).me().await.is_ok());
    assert!(server.api_with(&bea.token).me().await.is_err());

    assert_eq!(
        api_code(api.admin_login("ana", PASSWORD).await),
        (403, "device_required".to_owned())
    );
    assert_eq!(
        api_code(api.admin_login("ana", "wrong-password").await),
        (401, "invalid_credentials".to_owned())
    );
    assert_eq!(
        api_code(api.admin_login("nobody", PASSWORD).await),
        (401, "invalid_credentials".to_owned())
    );

    let again = api
        .login("ana", PASSWORD, &identity, "test device")
        .await
        .expect("second login");
    assert_eq!(
        api_code(server.api_with(&token.token).me().await),
        (401, "unauthorized".to_owned()),
        "one per device"
    );
    server
        .api_with(&again.token)
        .logout()
        .await
        .expect("logout");
    assert_eq!(
        api_code(server.api_with(&again.token).me().await),
        (401, "unauthorized".to_owned())
    );
    server.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn five_failures_per_minute_lock_the_account_and_the_ip() {
    let server = start(|_| {}).await;
    let admin = server.admin().await;
    server.user(&admin, "carla").await;
    let api = server.api();
    for _ in 0..5 {
        assert_eq!(
            api_code(api.admin_login("carla", "wrong-password").await),
            (401, "invalid_credentials".to_owned())
        );
    }
    let identity = Identity::generate().expect("identity");
    assert_eq!(
        api_code(api.login("carla", PASSWORD, &identity, "device").await),
        (429, "too_many_attempts".to_owned()),
        "not even with the right password"
    );
    assert_eq!(
        api_code(api.admin_login(ADMIN, PASSWORD).await),
        (429, "too_many_attempts".to_owned()),
        "the IP is locked too"
    );
    server.stop().await;
}
