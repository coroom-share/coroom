use super::*;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountStore {
    data_dir: Option<PathBuf>,
    headless: bool,
}

impl AccountStore {
    pub fn new(data_dir: Option<&Path>, headless: bool) -> Self {
        Self {
            data_dir: data_dir.map(Path::to_path_buf),
            headless,
        }
    }

    fn base_dir(&self) -> PathBuf {
        self.data_dir.clone().unwrap_or_else(default_data_dir)
    }

    fn uses_keyring(&self) -> bool {
        self.data_dir.is_none() && !self.headless && KeyringStore::is_available()
    }

    fn store(&self, host: &str) -> CredentialStore {
        if self.data_dir.is_none()
            && !self.headless
            && let Some(key) = crate::portal::seal_key()
        {
            return CredentialStore::sealed(self.base_dir(), host, key);
        }
        if self.uses_keyring() {
            CredentialStore::keyring(host)
        } else {
            CredentialStore::file(self.base_dir(), host)
        }
    }

    fn last_path(&self) -> PathBuf {
        self.base_dir().join("servers").join("last")
    }
}

impl AccountStorage for AccountStore {
    fn load_secret(&self, host: &str) -> Result<Option<Zeroizing<String>>, String> {
        self.store(host).load().map_err(|err| err.to_string())
    }

    fn save_secret(&self, host: &str, secret: &str) -> Result<String, String> {
        let store = self.store(host);
        store.save(secret).map_err(|err| err.to_string())?;
        Ok(store.describe())
    }

    fn delete_secret(&self, host: &str) -> Result<(), String> {
        self.store(host).delete().map_err(|err| err.to_string())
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
        load_identity(self.data_dir.as_deref(), self.headless)
    }
}

pub fn device_name() -> String {
    let from_env = ["HOSTNAME", "COMPUTERNAME"].iter().find_map(|var| {
        std::env::var(var)
            .ok()
            .filter(|name| !name.trim().is_empty())
    });
    let name = from_env.or_else(|| {
        std::fs::read_to_string("/etc/hostname")
            .ok()
            .map(|name| name.trim().to_owned())
            .filter(|name| !name.is_empty())
    });
    name.unwrap_or_else(|| "computer".to_owned())
}
