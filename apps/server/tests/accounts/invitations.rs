use coroom_server::config::Registration;
use coroom_transport::crypto::Identity;
use coroom_transport::proto::api::CreateInvitation;
use http::Method;
use serde_json::Value;

use crate::common::{PASSWORD, start};
use crate::{api_code, raw};

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn invitations_are_single_use_expire_and_can_be_revoked() {
    let server = start(|_| {}).await;
    let admin = server.admin().await;
    let api = server.api();
    let created = admin
        .create_invitation(&CreateInvitation {
            note: "for Ana".to_owned(),
            hours: None,
        })
        .await
        .expect("invitation");
    assert_eq!(created.invitation.state, "pending");
    assert_eq!(
        created.invitation.expires_at - created.invitation.created_at,
        72 * 3600
    );
    let ana = api
        .redeem_invitation(&created.code.to_lowercase(), "ana", PASSWORD, Some("Ana"))
        .await
        .expect("redeem");
    assert_eq!(
        (ana.username.as_str(), ana.display_name.as_str()),
        ("ana", "Ana")
    );
    let invalid = (404, "invalid_invitation".to_owned());
    assert_eq!(
        api_code(
            api.redeem_invitation(&created.code, "bea", PASSWORD, None)
                .await
        ),
        invalid,
        "single use"
    );
    let identity = Identity::generate().expect("identity");
    api.login("ana", PASSWORD, &identity, "laptop")
        .await
        .expect("the redeemed account signs in");

    let expired = admin
        .create_invitation(&CreateInvitation::default())
        .await
        .expect("invitation");
    let pool = sqlx::SqlitePool::connect(&format!(
        "sqlite://{}",
        server.dir.path().join("coroom.db").display()
    ))
    .await
    .expect("database");
    sqlx::query("UPDATE invitations SET expires_at = 1 WHERE id = ?")
        .bind(i64::try_from(expired.invitation.id).expect("id"))
        .execute(&pool)
        .await
        .expect("expire");
    pool.close().await;
    assert_eq!(
        api_code(
            api.redeem_invitation(&expired.code, "bea", PASSWORD, None)
                .await
        ),
        invalid,
        "expired"
    );
    let revoked = admin
        .create_invitation(&CreateInvitation::default())
        .await
        .expect("invitation");
    let path = format!("/admin/invitations/{}", revoked.invitation.id);
    let (status, _) = raw(&admin, Method::DELETE, &path, Value::Null).await;
    assert_eq!(status, 200);
    assert_eq!(
        api_code(
            api.redeem_invitation(&revoked.code, "bea", PASSWORD, None)
                .await
        ),
        invalid,
        "revoked"
    );
    let (_, list) = raw(&admin, Method::GET, "/admin/invitations", Value::Null).await;
    let states: Vec<&str> = list["invitations"]
        .as_array()
        .expect("list")
        .iter()
        .filter_map(|invitation| invitation["state"].as_str())
        .collect();
    assert_eq!(states, ["revoked", "expired", "used"]);
    server.stop().await;

    let server = start(|config| config.registration = Registration::Admin).await;
    let admin = server.admin().await;
    assert_eq!(
        api_code(admin.create_invitation(&CreateInvitation::default()).await),
        (403, "invitations_disabled".to_owned())
    );
    assert_eq!(
        api_code(
            server
                .api()
                .redeem_invitation("ABCD-EFGH-JKLM", "ana", PASSWORD, None)
                .await
        ),
        (403, "invitations_disabled".to_owned())
    );
    server.stop().await;
}
