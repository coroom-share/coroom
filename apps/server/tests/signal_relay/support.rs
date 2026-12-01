use std::net::SocketAddr;
use std::time::Duration;

use coroom_server::{Config, Server};
use coroom_transport::crypto::Identity;
use coroom_transport::proto::signal::{HOST_PEER_ID, SignalMessage, is_valid_room_code};
use coroom_transport::{Endpoint, EndpointOptions, RelayInfo, ServerTrust, SignalClient};
use tokio::sync::oneshot;

pub const TIMEOUT: Duration = Duration::from_secs(10);
pub const TOKEN: &str = "change-me";
pub const RELAY_MAX_KBPS: u32 = 400_000;

pub struct Running {
    pub url: String,
    pub udp: SocketAddr,
    pub trust: ServerTrust,
    tcp: SocketAddr,
    stop: Option<oneshot::Sender<()>>,
    task: tokio::task::JoinHandle<Result<(), coroom_server::ServerError>>,
    _dir: tempfile::TempDir,
}

impl Running {
    pub async fn stop(mut self) {
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
        let _ = tokio::time::timeout(TIMEOUT, &mut self.task).await;
    }
}

pub async fn start_server() -> Running {
    let dir = tempfile::tempdir().expect("temporary directory");
    let any: SocketAddr = "127.0.0.1:0".parse().expect("address");
    let mut config = Config::self_signed(any, any, dir.path().to_owned());
    config.dev_token = Some(TOKEN.to_owned());
    config.max_guests_per_room = 2;
    config.relay_max_kbps = RELAY_MAX_KBPS;
    config.tcp_plain = true;
    let server = Server::bind(&config).await.expect("server start");
    let udp = server.udp_addr();
    let url = format!("https://127.0.0.1:{}", udp.port());
    let trust = ServerTrust::Fingerprint(server.fingerprint().to_owned());
    let tcp = server.tcp_addr();
    let (stop_tx, stop_rx) = oneshot::channel::<()>();
    let task = tokio::spawn(server.run(async move {
        let _ = stop_rx.await;
    }));
    Running {
        url,
        udp,
        trust,
        tcp,
        stop: Some(stop_tx),
        task,
        _dir: dir,
    }
}

pub struct Client {
    pub identity: Identity,
    pub endpoint: Endpoint,
    pub signal: SignalClient,
}

pub async fn client(server: &Running) -> Client {
    let identity = Identity::generate().expect("identity");
    let endpoint = Endpoint::bind(
        &identity,
        Some("127.0.0.1:0".parse().expect("address")),
        EndpointOptions::default(),
    )
    .expect("endpoint");
    let signal = tokio::time::timeout(
        TIMEOUT,
        SignalClient::connect(&server.url, TOKEN, &endpoint, &server.trust),
    )
    .await
    .expect("signalling in time")
    .expect("signalling");
    Client {
        identity,
        endpoint,
        signal,
    }
}

pub async fn next(client: &mut Client) -> SignalMessage {
    tokio::time::timeout(TIMEOUT, client.signal.next_event())
        .await
        .expect("message in time")
        .expect("message")
        .expect("session open")
}

pub fn relay_info(client: &Client, message: SignalMessage) -> RelayInfo {
    let SignalMessage::RelayToken { token, max_kbps } = message else {
        panic!("expected RelayToken: {message:?}");
    };
    RelayInfo {
        addr: client.signal.server_addr(),
        token,
        max_kbps,
    }
}

pub async fn health(server: &Running) -> serde_json::Value {
    let stream = tokio::net::TcpStream::connect(server.tcp)
        .await
        .expect("TCP connection");
    let (mut sender, connection) =
        hyper::client::conn::http1::handshake(hyper_util::rt::TokioIo::new(stream))
            .await
            .expect("HTTP/1.1 handshake");
    tokio::spawn(connection);
    let request = http::Request::get("/health")
        .header(http::header::HOST, "localhost")
        .body(http_body_util::Empty::<bytes::Bytes>::new())
        .expect("request");
    let response = sender.send_request(request).await.expect("response");
    let body = http_body_util::BodyExt::collect(response.into_body())
        .await
        .expect("body")
        .to_bytes();
    serde_json::from_slice(&body).expect("JSON")
}

pub async fn room(
    host: &mut Client,
    guest: &mut Client,
) -> (String, SignalMessage, SignalMessage, u32) {
    host.signal
        .send(&SignalMessage::CreateRoom {
            identity_pk: host.identity.public_key(),
            name: "Test room".to_owned(),
        })
        .await
        .expect("CreateRoom");
    let SignalMessage::RoomCreated { code } = next(host).await else {
        panic!("expected RoomCreated");
    };
    assert!(is_valid_room_code(&code), "{code}");
    let host_token = next(host).await;
    guest
        .signal
        .send(&SignalMessage::JoinRoom {
            code: code.to_lowercase(),
            identity_pk: guest.identity.public_key(),
            key_package: b"key-package".to_vec(),
        })
        .await
        .expect("JoinRoom");
    let SignalMessage::Joined {
        host_pk,
        your_peer_id,
        ..
    } = next(guest).await
    else {
        panic!("expected Joined");
    };
    assert_eq!(host_pk, host.identity.public_key());
    assert_ne!(your_peer_id, HOST_PEER_ID);
    let guest_token = next(guest).await;
    assert_eq!(
        next(host).await,
        SignalMessage::PeerJoined {
            peer_id: your_peer_id,
            identity_pk: guest.identity.public_key(),
            key_package: b"key-package".to_vec(),
            user: 0,
            name: "development".to_owned(),
            avatar: None,
            device: None,
        }
    );
    (code, host_token, guest_token, your_peer_id)
}
