use std::net::SocketAddr;
use std::ops::{Deref, DerefMut};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use coroom_server::{Config, Server};
use coroom_session::remote::RemoteConfig;
use coroom_transport::ServerTrust;
use coroom_transport::api::ApiClient;
use coroom_transport::crypto::Identity;
use coroom_transport::proto::api::CreateUser;

use super::stall_watch;

pub const DEV_TOKEN: &str = "change-me";

pub const PASSWORD: &str = "change-me-please";

pub struct Account {
    pub identity: Identity,
    pub config: RemoteConfig,
    pub user: u64,
    pub username: String,
}

impl Deref for Account {
    type Target = RemoteConfig;

    fn deref(&self) -> &RemoteConfig {
        &self.config
    }
}

impl DerefMut for Account {
    fn deref_mut(&mut self) -> &mut RemoteConfig {
        &mut self.config
    }
}

pub struct TestServer {
    pub url: String,
    pub trust: ServerTrust,
    pub runtime: tokio::runtime::Runtime,
    tcp_port: u16,
    admin: Option<ApiClient>,
    dev: bool,
    next: AtomicU32,
    stop: Option<tokio::sync::oneshot::Sender<()>>,
    _dir: tempfile::TempDir,
}

impl TestServer {
    pub fn start() -> Self {
        Self::launch(false)
    }

    pub fn start_dev() -> Self {
        Self::launch(true)
    }

    fn launch(dev: bool) -> Self {
        stall_watch();
        let dir = tempfile::tempdir().expect("temporary directory");
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .expect("server runtime");
        let any: SocketAddr = "127.0.0.1:0".parse().expect("address");
        let mut config = Config::self_signed(any, any, dir.path().to_owned());
        config.public_host = "127.0.0.1".to_owned();
        if dev {
            config.dev_token = Some(DEV_TOKEN.to_owned());
        }
        let server = runtime
            .block_on(Server::bind(&config))
            .expect("server start");
        let url = format!("https://127.0.0.1:{}", server.udp_addr().port());
        let trust = ServerTrust::Fingerprint(server.fingerprint());
        let tcp_port = server.tcp_addr().port();
        let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
        runtime.spawn(server.run(async move {
            let _ = stopped.await;
        }));
        let mut test = Self {
            url,
            trust,
            runtime,
            tcp_port,
            admin: None,
            dev,
            next: AtomicU32::new(1),
            stop: Some(stop),
            _dir: dir,
        };
        if !dev {
            let api = test.api();
            let admin = test.runtime.block_on(async {
                api.setup("admin", PASSWORD).await.expect("setup");
                api.admin_login("admin", PASSWORD)
                    .await
                    .expect("administrator login")
            });
            test.admin = Some(test.api().with_token(admin.token));
        }
        test
    }

    pub fn api(&self) -> ApiClient {
        ApiClient::new(&self.url, self.trust.clone())
            .expect("client")
            .with_tcp_port(self.tcp_port)
    }

    fn remote_config(&self, token: &str) -> RemoteConfig {
        let mut config = RemoteConfig::new(&self.url, token, self.trust.clone());
        config.bind = Some("127.0.0.1:0".parse().expect("address"));
        config.port_mapping = false;
        config
    }

    pub fn config(&self) -> Account {
        let n = self.next.fetch_add(1, Ordering::Relaxed);
        let identity = Identity::generate().expect("identity");
        if self.dev {
            return Account {
                identity,
                config: self.remote_config(DEV_TOKEN),
                user: 0,
                username: "development".to_owned(),
            };
        }
        let username = format!("player{n}");
        let admin = self.admin.as_ref().expect("administrator");
        let api = self.api();
        let token = self.runtime.block_on(async {
            admin
                .create_user(&CreateUser {
                    username: username.clone(),
                    password: PASSWORD.to_owned(),
                    display_name: Some(format!("Player {n}")),
                    is_admin: false,
                })
                .await
                .expect("user creation");
            api.login(&username, PASSWORD, &identity, "test device")
                .await
                .expect("user login")
        });
        Account {
            identity,
            config: self.remote_config(&token.token),
            user: token.user.id,
            username,
        }
    }

    pub fn session(&self, account: &Account) -> coroom_desktop::account::Session {
        let ServerTrust::Fingerprint(fingerprint) = &self.trust else {
            unreachable!("the test server is pinned by its fingerprint");
        };
        coroom_desktop::account::Session {
            credentials: coroom_desktop::account::Credentials {
                server: self.url.clone(),
                username: account.username.clone(),
                display_name: account.username.clone(),
                user_id: account.user,
                token: account.config.token.clone(),
                expires_at: i64::MAX,
                trust_fingerprint: Some(fingerprint.clone()),
                tcp_port: Some(self.tcp_port),
            },
            trust: self.trust.clone(),
        }
    }

    pub fn befriend(&self, a: &Account, b: &Account) {
        let api_a = self.api().with_token(a.config.token.clone());
        let api_b = self.api().with_token(b.config.token.clone());
        let b_name = b.username.clone();
        self.runtime.block_on(async {
            api_a.add_friend(&b_name).await.expect("friend request");
            let incoming = api_b.friends().await.expect("friends").incoming;
            api_b.accept_friend(incoming[0].id).await.expect("accept");
        });
    }
}

impl Drop for TestServer {
    fn drop(&mut self) {
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}
