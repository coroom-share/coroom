mod relay;
mod signal;
mod state;

use std::net::{Ipv4Addr, SocketAddr};
use std::path::Path;
use std::sync::Arc;

use http::Method;

use crate::config::Config;
use crate::relay::{Relay, Token};
use crate::routes::dispatch;
use crate::{ServerError, ServerState};
use coroom_transport::socket::HookedSocket;

pub use relay::relay_source;

pub const DEV_TOKEN: &str = "change-me";

pub const ADMIN_PASSWORD: &str = "change-me-please";

pub const METHODS: [Method; 5] = [
    Method::GET,
    Method::POST,
    Method::PATCH,
    Method::DELETE,
    Method::PUT,
];

pub struct Harness {
    runtime: tokio::runtime::Runtime,
    state: Arc<ServerState>,
    admin_token: String,
    relay_socket: Arc<HookedSocket<Relay>>,
    relay_tokens: [Token; 2],
}

impl std::fmt::Debug for Harness {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Harness").finish_non_exhaustive()
    }
}

impl Harness {
    pub fn new(dir: &Path) -> Result<Harness, ServerError> {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|err| ServerError::Config(err.to_string()))?;
        let any: SocketAddr = (Ipv4Addr::LOCALHOST, 4433).into();
        let mut config = Config::self_signed(any, any, dir.to_owned());
        config.dev_token = Some(DEV_TOKEN.to_owned());
        config.public_host = "coroom.example.com".to_owned();
        let state = runtime.block_on(state::build(config, any))?;
        let relay_socket = {
            let _guard = runtime.enter();
            std::net::UdpSocket::bind((Ipv4Addr::LOCALHOST, 0))
                .and_then(|socket| HookedSocket::new(socket, Arc::clone(&state.relay)))
                .map_err(|err| ServerError::Config(err.to_string()))?
        };
        let relay_tokens = relay::grant_tokens(&state.relay)?;
        let mut harness = Harness {
            runtime,
            state,
            admin_token: String::new(),
            relay_socket,
            relay_tokens,
        };
        let setup = format!(r#"{{"username":"admin","password":"{ADMIN_PASSWORD}"}}"#);
        harness.request(&Method::POST, "/api/v1/setup", None, setup.as_bytes());
        let (status, body) =
            harness.request(&Method::POST, "/api/v1/auth/login", None, setup.as_bytes());
        if status == 200
            && let Ok(value) = serde_json::from_slice::<serde_json::Value>(&body)
            && let Some(token) = value.get("token").and_then(|token| token.as_str())
        {
            harness.admin_token = token.to_owned();
        }
        Ok(harness)
    }

    pub fn open_rooms(&self) -> usize {
        self.state.hub.rooms()
    }

    pub fn admin_token(&self) -> &str {
        &self.admin_token
    }

    pub fn request(
        &self,
        method: &Method,
        path: &str,
        auth: Option<&str>,
        body: &[u8],
    ) -> (u16, Vec<u8>) {
        let request = state::request(method.clone(), path, auth, body);
        let response = self.runtime.block_on(dispatch(&self.state, request));
        (response.status.as_u16(), response.body)
    }
}
