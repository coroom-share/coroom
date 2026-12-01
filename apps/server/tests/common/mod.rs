#![allow(dead_code)]

use std::net::SocketAddr;
use std::time::Duration;

use coroom_server::{Config, Server};
use coroom_transport::api::ApiClient;
use coroom_transport::crypto::Identity;
use coroom_transport::proto::api::{CreateUser, SessionToken};
use coroom_transport::{Endpoint, EndpointOptions, ServerTrust, SignalClient};
use tokio::sync::oneshot;
pub const TIMEOUT: Duration = Duration::from_secs(10);
pub const PASSWORD: &str = "change-me-please";
pub const ADMIN: &str = "admin";
pub struct Running {
    pub url: String,
    pub trust: ServerTrust,
    pub tcp: SocketAddr,
    pub config: Config,
    stop: Option<oneshot::Sender<()>>,
    task: tokio::task::JoinHandle<Result<(), coroom_server::ServerError>>,
    pub dir: tempfile::TempDir,
}

impl Running {
    pub async fn stop(mut self) -> tempfile::TempDir {
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
        let _ = tokio::time::timeout(TIMEOUT, &mut self.task).await;
        self.dir
    }
    pub fn api(&self) -> ApiClient {
        ApiClient::new(&self.url, self.trust.clone())
            .expect("client")
            .with_tcp_port(self.tcp.port())
    }
    pub fn api_with(&self, token: &str) -> ApiClient {
        self.api().with_token(token)
    }
    pub async fn admin(&self) -> ApiClient {
        let api = self.api();
        api.setup(ADMIN, PASSWORD)
            .await
            .expect("first administrator");
        let session = api.admin_login(ADMIN, PASSWORD).await.expect("web login");
        self.api_with(&session.token)
    }
    pub async fn user(&self, admin: &ApiClient, name: &str) -> (Identity, SessionToken) {
        admin
            .create_user(&CreateUser {
                username: name.to_owned(),
                password: PASSWORD.to_owned(),
                display_name: Some(format!("{name} (test)")),
                is_admin: false,
            })
            .await
            .expect("user creation");
        self.login(name).await
    }
    pub async fn login(&self, name: &str) -> (Identity, SessionToken) {
        let identity = Identity::generate().expect("identity");
        let token = self
            .api()
            .login(name, PASSWORD, &identity, "test device")
            .await
            .expect("login");
        (identity, token)
    }
    pub async fn signal(&self, identity: &Identity, token: &str) -> (Endpoint, SignalClient) {
        let endpoint = Endpoint::bind(
            identity,
            Some("127.0.0.1:0".parse().expect("address")),
            EndpointOptions::default(),
        )
        .expect("endpoint");
        let signal = tokio::time::timeout(
            TIMEOUT,
            SignalClient::connect(&self.url, token, &endpoint, &self.trust),
        )
        .await
        .expect("signalling in time")
        .expect("signalling");
        (endpoint, signal)
    }
}

pub fn config(dir: &std::path::Path) -> Config {
    let any: SocketAddr = "127.0.0.1:0".parse().expect("address");
    let mut config = Config::self_signed(any, any, dir.to_owned());
    config.public_host = "127.0.0.1".to_owned();
    config
}

pub async fn start(adjust: impl FnOnce(&mut Config)) -> Running {
    let dir = tempfile::tempdir().expect("temporary directory");
    let mut config = config(dir.path());
    adjust(&mut config);
    start_with(config, dir).await
}

pub async fn start_with(config: Config, dir: tempfile::TempDir) -> Running {
    let server = Server::bind(&config).await.expect("server start");
    let url = format!("https://127.0.0.1:{}", server.udp_addr().port());
    let trust = ServerTrust::Fingerprint(server.fingerprint());
    let tcp = server.tcp_addr();
    let (stop_tx, stop_rx) = oneshot::channel::<()>();
    let task = tokio::spawn(server.run(async move {
        let _ = stop_rx.await;
    }));
    Running {
        url,
        trust,
        tcp,
        config,
        stop: Some(stop_tx),
        task,
        dir,
    }
}

pub async fn next(signal: &mut SignalClient) -> coroom_transport::proto::signal::SignalMessage {
    tokio::time::timeout(TIMEOUT, signal.next_event())
        .await
        .expect("message in time")
        .expect("message")
        .expect("open session")
}

pub async fn next_matching<T>(
    signal: &mut SignalClient,
    mut pick: impl FnMut(coroom_transport::proto::signal::SignalMessage) -> Option<T>,
) -> T {
    loop {
        if let Some(found) = pick(next(signal).await) {
            return found;
        }
    }
}
