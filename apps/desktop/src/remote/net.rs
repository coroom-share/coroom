use super::*;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetOptions {
    pub server: Option<String>,
    pub dev_token: Option<String>,
    pub trust_fingerprint: Option<String>,
    pub force_relay: bool,
    pub port_mapping: bool,
    pub data_dir: Option<PathBuf>,
    pub headless: bool,
    pub local_port: Option<u16>,
    #[cfg(debug_assertions)]
    pub insecure_no_sframe: bool,
}

pub fn default_data_dir() -> PathBuf {
    let from = |var: &str| {
        std::env::var_os(var)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
    };
    if let Some(dir) = from("COROOM_DATA_DIR") {
        return dir;
    }
    if let Some(dir) = from("XDG_DATA_HOME") {
        return dir.join("coroom");
    }
    if let Some(dir) = from("APPDATA") {
        return dir.join("coroom");
    }
    if let Some(home) = from("HOME") {
        return home.join(".local").join("share").join("coroom");
    }
    PathBuf::from("coroom-data")
}

pub fn load_identity(
    data_dir: Option<&Path>,
    headless: bool,
) -> Result<(Identity, String), String> {
    let file = |dir: &Path| -> Result<(Identity, String), String> {
        let store = FileStore::new(dir);
        let identity = Identity::load_or_create(&store as &dyn IdentityStore)
            .map_err(|err| format!("could not load the identity: {err}"))?;
        Ok((identity, store.path().display().to_string()))
    };
    if let Some(dir) = data_dir {
        return file(dir);
    }
    if !headless && let Some(key) = crate::portal::seal_key() {
        let store = coroom_transport::crypto::SealedFile::identity(default_data_dir(), key);
        let identity = Identity::load_or_create(&store)
            .map_err(|err| format!("could not load the identity: {err}"))?;
        return Ok((
            identity,
            format!("{} (sealed with the Secret portal)", store.path().display()),
        ));
    }
    if !headless && KeyringStore::is_available() {
        match Identity::load_or_create(&KeyringStore::new()) {
            Ok(identity) => return Ok((identity, "system keyring".to_owned())),
            Err(err) => eprintln!("Warning: the keyring did not answer ({err}); a file is used."),
        }
    }
    file(&default_data_dir())
}

impl NetOptions {
    pub fn account(&self) -> AccountOptions {
        AccountOptions {
            server: self.server.clone(),
            trust_fingerprint: self.trust_fingerprint.clone(),
            tcp_port: None,
            data_dir: self.data_dir.clone(),
            headless: self.headless,
        }
    }

    pub fn session(&self) -> Result<account::Session, String> {
        account::session(&self.account())
    }
}

pub fn remote_config(net: &NetOptions) -> Result<RemoteConfig, String> {
    let (server, token, trust) = match net.dev_token.as_deref().filter(|t| !t.is_empty()) {
        Some(dev) => {
            let store = AccountStore::new(net.data_dir.as_deref(), net.headless);
            let server = store.server(net.server.as_deref())?;
            let fingerprint = net.trust_fingerprint.clone().or_else(|| {
                store
                    .load(&server)
                    .ok()
                    .flatten()
                    .and_then(|credentials| credentials.trust_fingerprint)
            });
            let trust = account::trust_for(fingerprint.as_deref())?;
            (server, dev.to_owned(), trust)
        }
        None => {
            let session = net.session()?;
            (
                session.credentials.server.clone(),
                session.credentials.token.clone(),
                session.trust,
            )
        }
    };
    let mut config = RemoteConfig::new(server, token, trust);
    config.force_relay = net.force_relay;
    config.port_mapping = net.port_mapping;
    config.bind = net
        .local_port
        .filter(|port| *port != 0)
        .map(|port| std::net::SocketAddr::from((std::net::Ipv6Addr::UNSPECIFIED, port)));
    #[cfg(debug_assertions)]
    {
        config.insecure_no_sframe = net.insecure_no_sframe;
    }
    config.pacing = coroom_transport::media::PacingConfig::from_env();
    Ok(config)
}
