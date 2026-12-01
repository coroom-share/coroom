use std::path::{Path, PathBuf};

use coroom_session::account::{AccountStorage, Zeroizing};
use coroom_transport::crypto::{CredentialStore, Identity, IdentityStore, SealKey, SealedFile};

#[derive(Debug, Clone)]
pub struct SealedStore {
    dir: PathBuf,
    key: SealKey,
}

impl SealedStore {
    pub fn new(dir: impl Into<PathBuf>, secret: &[u8]) -> Result<Self, String> {
        if secret.len() < 16 {
            return Err("the app secret is too short".to_owned());
        }
        let key = SealKey::derive(secret).map_err(|err| err.to_string())?;
        Ok(Self {
            dir: dir.into(),
            key,
        })
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn credentials(&self, host: &str) -> CredentialStore {
        CredentialStore::sealed(&self.dir, host, self.key.clone())
    }

    fn last_path(&self) -> PathBuf {
        self.dir.join("servers").join("last")
    }
}

impl AccountStorage for SealedStore {
    fn load_secret(&self, host: &str) -> Result<Option<Zeroizing<String>>, String> {
        self.credentials(host).load().map_err(|err| err.to_string())
    }

    fn save_secret(&self, host: &str, secret: &str) -> Result<String, String> {
        let store = self.credentials(host);
        store.save(secret).map_err(|err| err.to_string())?;
        Ok(store.describe())
    }

    fn delete_secret(&self, host: &str) -> Result<(), String> {
        self.credentials(host)
            .delete()
            .map_err(|err| err.to_string())
    }

    fn last_server(&self) -> Option<String> {
        std::fs::read_to_string(self.last_path())
            .ok()
            .map(|text| text.trim().to_owned())
            .filter(|text| !text.is_empty())
    }

    fn set_last_server(&self, url: &str) {
        let path = self.last_path();
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(path, format!("{url}\n"));
    }

    fn load_identity(&self) -> Result<(Identity, String), String> {
        let store = SealedFile::identity(&self.dir, self.key.clone());
        let identity = Identity::load_or_create(&store as &dyn IdentityStore)
            .map_err(|err| format!("could not load the identity: {err}"))?;
        Ok((identity, store.path().display().to_string()))
    }
}

#[cfg(test)]
mod tests;
