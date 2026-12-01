use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex, OnceLock};

use coroom_transport::api::ApiClient;
use coroom_transport::{ServerTrust, TransportError};

use super::{Credentials, Session};

pub fn normalize_fingerprint(fingerprint: &str) -> Result<String, String> {
    let fingerprint = fingerprint.trim().replace(':', "").to_ascii_lowercase();
    if fingerprint.len() != 64 || !fingerprint.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(
            "the certificate fingerprint must be a hexadecimal SHA-256 (64 characters)".to_owned(),
        );
    }
    Ok(fingerprint)
}

pub fn trust_for(fingerprint: Option<&str>) -> Result<ServerTrust, String> {
    match fingerprint {
        Some(fingerprint) => Ok(ServerTrust::Fingerprint(normalize_fingerprint(
            fingerprint,
        )?)),
        None => ServerTrust::system_roots().map_err(|err| err.to_string()),
    }
}

pub fn runtime() -> Result<&'static tokio::runtime::Runtime, String> {
    static RUNTIME: OnceLock<Result<tokio::runtime::Runtime, String>> = OnceLock::new();
    RUNTIME
        .get_or_init(|| {
            tokio::runtime::Builder::new_multi_thread()
                .worker_threads(1)
                .thread_name("coroom-api")
                .enable_all()
                .build()
                .map_err(|err| format!("could not start the network: {err}"))
        })
        .as_ref()
        .map_err(Clone::clone)
}

type ClientKey = (String, String, Option<String>, Option<u16>);

static CLIENTS: LazyLock<Mutex<HashMap<ClientKey, Arc<ApiClient>>>> = LazyLock::new(Mutex::default);

pub(super) fn client_key(credentials: &Credentials, trust: &ServerTrust) -> ClientKey {
    let fingerprint = match trust {
        ServerTrust::Fingerprint(fingerprint) => Some(fingerprint.clone()),
        _ => None,
    };
    (
        credentials.server.clone(),
        credentials.token.clone(),
        fingerprint,
        credentials.tcp_port,
    )
}

pub(super) fn keep_client(key: ClientKey, client: ApiClient) -> Arc<ApiClient> {
    let client = Arc::new(client);
    if let Ok(mut clients) = CLIENTS.lock() {
        clients.retain(|cached, _| cached.0 != key.0);
        clients.insert(key, Arc::clone(&client));
    }
    client
}

pub(super) fn forget_client(server: &str) {
    if let Ok(mut clients) = CLIENTS.lock() {
        clients.retain(|cached, _| cached.0 != server);
    }
}

pub fn api_error(err: TransportError) -> String {
    match err {
        TransportError::Api { message, .. } => message,
        other => format!("could not talk to the server: {other}"),
    }
}

impl Session {
    pub fn api(&self) -> Result<Arc<ApiClient>, String> {
        let key = client_key(&self.credentials, &self.trust);
        if let Some(client) = CLIENTS.lock().ok().and_then(|c| c.get(&key).cloned()) {
            return Ok(client);
        }
        let mut client = ApiClient::new(&self.credentials.server, self.trust.clone())
            .map_err(|err| err.to_string())?
            .with_token(&self.credentials.token);
        if let Some(port) = self.credentials.tcp_port {
            client = client.with_tcp_port(port);
        }
        Ok(keep_client(key, client))
    }
}
