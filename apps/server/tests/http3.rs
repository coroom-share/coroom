use std::net::SocketAddr;

use coroom_server::{Config, Server, alt_svc_value};
use http::StatusCode;
use serde_json::{Value, json};
use tokio::sync::oneshot;

#[path = "http3/clients.rs"]
mod clients;

use clients::{Http3Client, TIMEOUT, TcpClient};

fn loopback() -> SocketAddr {
    let v6: SocketAddr = "[::1]:0".parse().expect("address");
    if std::net::UdpSocket::bind(v6).is_ok() {
        v6
    } else {
        eprintln!("IPv6 unavailable: the test uses 127.0.0.1");
        "127.0.0.1:0".parse().expect("address")
    }
}

fn check_health(health: &Value) {
    assert_eq!(health["status"], "ok", "{health}");
    for field in [
        "udp_reachable",
        "udp_checked_at",
        "users",
        "rooms",
        "relay_bytes",
        "relay_bytes_today",
        "relay_rooms",
    ] {
        assert!(health.get(field).is_some(), "missing {field}: {health}");
    }
    assert_eq!(health["users"], 0);
    assert_eq!(health["rooms"], 0);
    assert_eq!(health["relay_bytes_today"], 0);
}

#[tokio::test]
async fn health_and_version_over_http3_and_tcp() {
    let data_dir = tempfile::tempdir().expect("temporary directory");
    let loopback = loopback();
    let config = Config::self_signed(loopback, loopback, data_dir.path().to_owned());

    let server = Server::bind(&config).await.expect("server start");
    let udp_addr = server.udp_addr();
    let tcp_addr = server.tcp_addr();
    assert_ne!(udp_addr.port(), 0);
    assert_ne!(tcp_addr.port(), 0);
    assert_eq!(server.fingerprint().len(), 64);

    let (stop_tx, stop_rx) = oneshot::channel::<()>();
    let running = tokio::spawn(server.run(async move {
        let _ = stop_rx.await;
    }));
    let client = Http3Client::connect(udp_addr, data_dir.path()).await;
    let health = client.get("/health").await;
    assert_eq!(health.status, StatusCode::OK);
    assert_eq!(health.content_type.as_deref(), Some("application/json"));
    check_health(&health.json);

    let version = client.get("/version").await;
    assert_eq!(version.status, StatusCode::OK);
    assert_eq!(
        version.json,
        json!({
            "name": "coroom-server",
            "version": env!("CARGO_PKG_VERSION"),
            "protocol": coroom_transport::proto::PROTOCOL_VERSION,
            "source": "https://github.com/coroom-share/coroom",
        })
    );

    let missing = client.get("/nope").await;
    assert_eq!(missing.status, StatusCode::NOT_FOUND);
    assert_eq!(missing.json["error"], "not_found");
    let admin = client.get("/admin/").await;
    assert_eq!(admin.status, StatusCode::OK);
    assert!(admin.text.contains("<html"), "{}", admin.text);
    let setup = client.get("/api/v1/setup").await;
    assert_eq!(setup.json["needed"], true);
    client.close().await;
    let expected_alt_svc = alt_svc_value(udp_addr.port());
    let tcp = TcpClient::new(data_dir.path());
    let health = tcp.get(tcp_addr, "/health").await;
    assert_eq!(health.status, StatusCode::OK);
    check_health(&health.json);
    assert_eq!(health.alt_svc.as_deref(), Some(expected_alt_svc.as_str()));

    let version = tcp.get(tcp_addr, "/version").await;
    assert_eq!(version.status, StatusCode::OK);
    assert_eq!(
        version.json,
        json!({
            "name": "coroom-server",
            "version": env!("CARGO_PKG_VERSION"),
            "protocol": coroom_transport::proto::PROTOCOL_VERSION,
            "source": "https://github.com/coroom-share/coroom",
        })
    );
    assert_eq!(version.alt_svc.as_deref(), Some(expected_alt_svc.as_str()));

    let missing = tcp.get(tcp_addr, "/nope").await;
    assert_eq!(missing.status, StatusCode::NOT_FOUND);
    assert_eq!(missing.alt_svc.as_deref(), Some(expected_alt_svc.as_str()));
    let admin = tcp.get(tcp_addr, "/admin/admin.css").await;
    assert_eq!(admin.status, StatusCode::OK);
    assert!(admin.text.contains("color-scheme"));
    stop_tx.send(()).expect("shutdown signal");
    tokio::time::timeout(TIMEOUT, running)
        .await
        .expect("the server stops in time")
        .expect("the server task does not fail")
        .expect("the server ends without error");
}
