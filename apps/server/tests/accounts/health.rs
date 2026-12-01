use std::sync::Arc;
use std::time::{Duration, Instant};

use bytes::Bytes;
use coroom_transport::crypto::Identity;
use http::Method;
use http_body_util::BodyExt;
use serde_json::{Value, json};

use crate::common::{self, ADMIN, PASSWORD, TIMEOUT, start};
use crate::{api_code, raw};

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn administration_health_and_backup() {
    let server = start(|config| config.relay_max_kbps = 5_000).await;
    let admin = server.admin().await;
    let (_, ana) = server.user(&admin, "ana").await;

    let (_, users) = raw(&admin, Method::GET, "/admin/users", Value::Null).await;
    let names: Vec<&str> = users["users"]
        .as_array()
        .expect("list")
        .iter()
        .filter_map(|user| user["username"].as_str())
        .collect();
    assert_eq!(names, ["admin", "ana"]);
    assert_eq!(users["users"][1]["devices"], 1);
    let password_path = format!("/admin/users/{}/password", ana.user.id);
    let new_password = json!({ "password": "another-long-password" });
    let (status, _) = raw(&admin, Method::POST, &password_path, new_password).await;
    assert_eq!(status, 200);
    assert_eq!(
        api_code(server.api_with(&ana.token).me().await),
        (401, "unauthorized".to_owned())
    );
    let admin_id = users["users"][0]["id"].as_u64().expect("id");
    let admin_path = format!("/admin/users/{admin_id}");
    let demote = json!({ "is_admin": false });
    let (status, body) = raw(&admin, Method::PATCH, &admin_path, demote).await;
    assert_eq!((status, body["error"].clone()), (409, json!("last_admin")));
    let ana_api = server.api_with(&ana.token);
    let (status, body) = raw(&ana_api, Method::GET, "/admin/users", Value::Null).await;
    assert_eq!(
        (status, body["error"].clone()),
        (401, json!("unauthorized"))
    );

    let (_, settings) = raw(&admin, Method::GET, "/admin/settings", Value::Null).await;
    assert_eq!(settings["tls_mode"], "self-signed");
    assert_eq!(settings["registration"], "invite");
    assert_eq!(
        settings["source_url"],
        "https://github.com/coroom-share/coroom"
    );
    assert_eq!(settings["relay_max_kbps"], 5_000);
    assert_eq!(
        settings["certificate_fingerprint"].as_str().map(str::len),
        Some(64)
    );
    let (_, rooms) = raw(&admin, Method::GET, "/admin/rooms", Value::Null).await;
    assert_eq!(rooms, json!({ "rooms": [] }));

    let deadline = Instant::now() + TIMEOUT;
    let health = loop {
        let health = health_over_tcp(&server).await;
        if !health["udp_checked_at"].is_null() || Instant::now() > deadline {
            break health;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    };
    assert_eq!(health["users"], 2);
    assert_eq!(health["udp_reachable"], true, "{health}");
    assert!(
        health["udp_checked_at"]
            .as_str()
            .is_some_and(|at| at.ends_with('Z'))
    );
    assert_eq!(health["relay_bytes_today"], 0);

    let copy = server.dir.path().join("backup.db");
    coroom_server::backup(&server.config, &copy)
        .await
        .expect("backup");
    assert!(
        coroom_server::backup(&server.config, &copy).await.is_err(),
        "does not overwrite"
    );
    let dir = server.stop().await;
    let restored = tempfile::tempdir().expect("temporary directory");
    std::fs::copy(&copy, restored.path().join("coroom.db")).expect("restore");
    let server = common::start_with(common::config(restored.path()), restored).await;
    assert!(!server.api().setup_status().await.expect("status").needed);
    server
        .api()
        .admin_login(ADMIN, PASSWORD)
        .await
        .expect("the admin is still there");
    let identity = Identity::generate().expect("identity");
    server
        .api()
        .login("ana", "another-long-password", &identity, "new")
        .await
        .expect("ana with her new password");
    server.stop().await;
    drop(dir);
}

async fn health_over_tcp(server: &common::Running) -> Value {
    let mut roots = rustls::RootCertStore::empty();
    let path = coroom_server::tls::self_signed_cert_path(server.dir.path());
    for cert in rustls::pki_types::pem::PemObject::pem_file_iter(&path).expect("certificate") {
        let cert: rustls::pki_types::CertificateDer<'static> = cert.expect("certificate");
        roots.add(cert).expect("root");
    }
    let mut config = rustls::ClientConfig::builder_with_provider(Arc::new(
        rustls::crypto::aws_lc_rs::default_provider(),
    ))
    .with_safe_default_protocol_versions()
    .expect("TLS")
    .with_root_certificates(roots)
    .with_no_client_auth();
    config.alpn_protocols = vec![b"h2".to_vec()];
    let stream = tokio::net::TcpStream::connect(server.tcp)
        .await
        .expect("TCP");
    let name = rustls::pki_types::ServerName::try_from("localhost").expect("name");
    let tls = tokio_rustls::TlsConnector::from(Arc::new(config))
        .connect(name, stream)
        .await
        .expect("TLS");
    let (mut sender, connection) = hyper::client::conn::http2::handshake(
        hyper_util::rt::TokioExecutor::new(),
        hyper_util::rt::TokioIo::new(tls),
    )
    .await
    .expect("HTTP/2");
    tokio::spawn(connection);
    let request = http::Request::get("https://localhost/health")
        .body(http_body_util::Empty::<Bytes>::new())
        .expect("request");
    let response = sender.send_request(request).await.expect("response");
    let body = response
        .into_body()
        .collect()
        .await
        .expect("body")
        .to_bytes();
    serde_json::from_slice(&body).expect("JSON")
}
