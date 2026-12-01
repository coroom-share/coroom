mod common;

use std::io::Write;
use std::sync::{Arc, Mutex};

use common::{ADMIN, PASSWORD, start};
use coroom_transport::proto::api::{CreateUser, SetPassword};
use http::Method;
use tracing_subscriber::EnvFilter;
use tracing_subscriber::fmt::MakeWriter;
#[derive(Clone, Default)]
struct Captured(Arc<Mutex<Vec<u8>>>);

impl Captured {
    fn text(&self) -> String {
        let bytes = self.0.lock().unwrap_or_else(|p| p.into_inner()).clone();
        String::from_utf8_lossy(&bytes).into_owned()
    }
}

impl Write for Captured {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl<'a> MakeWriter<'a> for Captured {
    type Writer = Captured;

    fn make_writer(&'a self) -> Self::Writer {
        self.clone()
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_log_never_contains_passwords_or_tokens() {
    let captured = Captured::default();
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::new(
            std::env::var("COROOM_LOG_TEST_FILTER").unwrap_or_else(|_| {
                "debug,coroom_server=trace,coroom_transport=trace,coroom_proto=trace".to_owned()
            }),
        ))
        .with_ansi(false)
        .with_writer(captured.clone())
        .init();

    let server = start(|_| {}).await;
    let admin = server.admin().await;
    let admin_token = admin.token().map(str::to_owned).expect("web token");
    let secret_password = "another-long-test-password";
    admin
        .create_user(&CreateUser {
            username: "bea".to_owned(),
            password: secret_password.to_owned(),
            display_name: Some("Bea".to_owned()),
            is_admin: false,
        })
        .await
        .expect("user creation");
    let identity = coroom_transport::crypto::Identity::generate().expect("identity");
    let session = server
        .api()
        .login("bea", secret_password, &identity, "laptop")
        .await
        .expect("login with challenge");
    let (_endpoint, signal) = server.signal(&identity, &session.token).await;
    drop(signal);
    let wrong = "wrong-password-123";
    assert!(
        server
            .api()
            .login("bea", wrong, &identity, "laptop")
            .await
            .is_err()
    );
    let new_password = "new-password-from-the-administrator";
    let response = admin
        .raw(
            Method::POST,
            "/admin/users/2/password",
            Some(
                serde_json::to_vec(&SetPassword {
                    password: new_password.to_owned(),
                })
                .expect("JSON"),
            ),
        )
        .await
        .expect("password change");
    assert!(response.status.is_success(), "{:?}", response.status);
    server.stop().await;

    let log = captured.text();
    assert!(
        log.contains("coroom_server::admin") && log.contains("user=2"),
        "the log captured the server:\n{log}"
    );
    for (what, secret) in [
        ("administrator password", PASSWORD),
        ("user password", secret_password),
        ("wrong password", wrong),
        ("new password", new_password),
        ("web token", admin_token.as_str()),
        ("device token", session.token.as_str()),
    ] {
        assert!(!log.contains(secret), "the log contains the {what}");
    }
    assert!(!log.contains(ADMIN) || !log.contains(&format!("{ADMIN}:{PASSWORD}")));
    std::io::stderr()
        .write_all(format!("{} bytes of log checked\n", log.len()).as_bytes())
        .ok();
}
