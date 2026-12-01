use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use coroom_session::capture::ShareKind;
use coroom_transport::crypto::SealKey;
use serde::{Deserialize, Serialize};

pub fn in_flatpak() -> bool {
    std::env::var_os("FLATPAK_ID").is_some_and(|id| !id.is_empty())
        || std::path::Path::new("/.flatpak-info").exists()
}

pub fn seal_key() -> Option<SealKey> {
    static KEY: OnceLock<Option<SealKey>> = OnceLock::new();
    KEY.get_or_init(|| {
        if !in_flatpak() {
            return None;
        }
        match retrieve() {
            Ok(key) => Some(key),
            Err(err) => {
                tracing::warn!(error = %err, "the Secret portal did not answer; a file is used");
                None
            }
        }
    })
    .clone()
}

#[cfg(target_os = "linux")]
const SECRET_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);

#[cfg(target_os = "linux")]
fn retrieve() -> Result<SealKey, String> {
    std::thread::spawn(|| {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|err| err.to_string())?;
        let secret = runtime
            .block_on(async {
                tokio::time::timeout(SECRET_TIMEOUT, ashpd::desktop::secret::retrieve()).await
            })
            .map_err(|_| {
                format!(
                    "no answer in {} s (is there a secret service with a portal, such as gnome-keyring?)",
                    SECRET_TIMEOUT.as_secs()
                )
            })?
            .map_err(|err| err.to_string())?;
        SealKey::derive(&secret).map_err(|err| err.to_string())
    })
    .join()
    .map_err(|_| "the Secret portal thread ended badly".to_owned())?
}

#[cfg(not(target_os = "linux"))]
fn retrieve() -> Result<SealKey, String> {
    Err("the Secret portal only exists on Linux".to_owned())
}

pub const RESTORE_TOKENS_FILE: &str = "portal.json";

pub const REMEMBERS_SHARE_PERMISSION: bool = cfg!(target_os = "linux");

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct RestoreTokens {
    #[serde(skip_serializing_if = "Option::is_none")]
    screen: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    window: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    input: Option<String>,
}

impl RestoreTokens {
    pub fn load(path: &Path) -> Self {
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Self::default(),
            Err(err) => {
                tracing::warn!(
                    path = %path.display(),
                    error = %err,
                    "could not read the remembered portal permission; it will ask again"
                );
                return Self::default();
            }
        };
        serde_json::from_str(&text).unwrap_or_else(|err| {
            tracing::warn!(
                path = %path.display(),
                error = %err,
                "the remembered portal permission cannot be understood; it will ask again"
            );
            Self::default()
        })
    }

    pub fn get(&self, kind: ShareKind) -> Option<&str> {
        self.slot(kind).as_deref()
    }

    pub fn set(&mut self, kind: ShareKind, token: Option<String>) {
        *self.slot_mut(kind) = token.filter(|token| !token.is_empty());
    }

    pub fn input(&self) -> Option<&str> {
        self.input.as_deref()
    }

    pub fn set_input(&mut self, token: Option<String>) {
        self.input = token.filter(|token| !token.is_empty());
    }

    pub fn is_empty(&self) -> bool {
        self.screen.is_none() && self.window.is_none() && self.input.is_none()
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        if self.is_empty() {
            return match std::fs::remove_file(path) {
                Ok(()) => Ok(()),
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
                Err(err) => Err(t!("portal-could-not-forget-permission", err = err)),
            };
        }
        let text = serde_json::to_string_pretty(self)
            .map_err(|err| t!("portal-could-not-save-permission", err = err))?;
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)
                .map_err(|err| t!("portal-could-not-save-permission", err = err))?;
        }
        let temporary = path.with_extension(format!("json.{}.tmp", std::process::id()));
        write_private(&temporary, text.as_bytes())
            .and_then(|()| std::fs::rename(&temporary, path))
            .map_err(|err| {
                let _ = std::fs::remove_file(&temporary);
                t!("portal-could-not-save-permission", err = err)
            })
    }

    fn slot(&self, kind: ShareKind) -> &Option<String> {
        match kind {
            ShareKind::Screen => &self.screen,
            ShareKind::App => &self.window,
        }
    }

    fn slot_mut(&mut self, kind: ShareKind) -> &mut Option<String> {
        match kind {
            ShareKind::Screen => &mut self.screen,
            ShareKind::App => &mut self.window,
        }
    }
}

fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;

    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path)?.write_all(bytes)
}

pub fn restore_tokens_path() -> PathBuf {
    crate::ui::settings::data_dir().join(RESTORE_TOKENS_FILE)
}

mod share;
pub use share::{
    load_restore_tokens, remember_restore_token, restore_token_sink, saved_restore_token,
};

#[cfg(test)]
mod tests;
