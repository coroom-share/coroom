use coroom_transport::crypto::Identity;
use coroom_transport::signal::ServerUrl;

use super::{Credentials, Zeroizing};

pub trait AccountStorage {
    fn load_secret(&self, host: &str) -> Result<Option<Zeroizing<String>>, String>;

    fn save_secret(&self, host: &str, secret: &str) -> Result<String, String>;

    fn delete_secret(&self, host: &str) -> Result<(), String>;

    fn last_server(&self) -> Option<String>;

    fn set_last_server(&self, url: &str);

    fn load_identity(&self) -> Result<(Identity, String), String>;

    fn load(&self, url: &str) -> Result<Option<Credentials>, String> {
        let host = server_host(url)?;
        let Some(text) = self
            .load_secret(&host)
            .map_err(|err| format!("could not read the credentials: {err}"))?
        else {
            return Ok(None);
        };
        serde_json::from_str(&text)
            .map(Some)
            .map_err(|err| format!("the credentials for {host} are damaged ({err}); sign in again"))
    }

    fn save(&self, credentials: &Credentials) -> Result<String, String> {
        let host = server_host(&credentials.server)?;
        let text = serde_json::to_string(credentials)
            .map_err(|err| format!("could not save the credentials: {err}"))?;
        let place = self
            .save_secret(&host, &text)
            .map_err(|err| format!("could not save the credentials: {err}"))?;
        self.set_last_server(&credentials.server);
        Ok(place)
    }

    fn delete(&self, url: &str) -> Result<(), String> {
        let host = server_host(url)?;
        self.delete_secret(&host)
            .map_err(|err| format!("could not delete the credentials: {err}"))
    }

    fn server(&self, server: Option<&str>) -> Result<String, String> {
        match server {
            Some(server) => Ok(server.trim().trim_end_matches('/').to_owned()),
            None => self.last_server().ok_or_else(|| {
                "missing --server URL (you have not signed in to any server yet)".to_owned()
            }),
        }
    }
}

pub fn server_host(url: &str) -> Result<String, String> {
    ServerUrl::parse(url)
        .map(|url| url.host.to_ascii_lowercase())
        .map_err(|err| err.to_string())
}
