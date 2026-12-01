use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use zeroize::Zeroizing;

use crate::identity::{KeyringStore, StoreError, write_secret_file};
use crate::sealed::{SealKey, SealedFile};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CredentialStore {
    Keyring { service: String, user: String },
    File(PathBuf),
    Sealed(SealedFile),
}

pub fn host_file_name(host: &str) -> String {
    let name: String = host
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect();
    if name.is_empty() || name.chars().all(|c| c == '.') {
        "server".to_owned()
    } else {
        name
    }
}

impl CredentialStore {
    pub fn keyring(host: &str) -> Self {
        CredentialStore::Keyring {
            service: KeyringStore::SERVICE.to_owned(),
            user: format!("server:{}", host.to_ascii_lowercase()),
        }
    }

    pub fn file(dir: impl AsRef<Path>, host: &str) -> Self {
        CredentialStore::File(
            dir.as_ref()
                .join("servers")
                .join(format!("{}.json", host_file_name(host))),
        )
    }

    pub fn sealed(dir: impl AsRef<Path>, host: &str, key: SealKey) -> Self {
        let name = host_file_name(host);
        CredentialStore::Sealed(SealedFile::new(
            dir.as_ref().join("servers").join(format!("{name}.sealed")),
            format!("server:{name}"),
            key,
        ))
    }

    pub fn describe(&self) -> String {
        match self {
            CredentialStore::Keyring { service, user } => {
                format!("system keyring ({service}/{user})")
            }
            CredentialStore::File(path) => path.display().to_string(),
            CredentialStore::Sealed(file) => {
                format!("{} (sealed with the Secret portal)", file.path().display())
            }
        }
    }

    fn entry(service: &str, user: &str) -> Result<keyring::Entry, StoreError> {
        keyring::Entry::new(service, user).map_err(|err| StoreError::Keyring(err.to_string()))
    }

    pub fn load(&self) -> Result<Option<Zeroizing<String>>, StoreError> {
        match self {
            CredentialStore::Keyring { service, user } => {
                match Self::entry(service, user)?.get_password() {
                    Ok(secret) => Ok(Some(Zeroizing::new(secret))),
                    Err(keyring::Error::NoEntry) => Ok(None),
                    Err(err) => Err(StoreError::Keyring(err.to_string())),
                }
            }
            CredentialStore::File(path) => match fs::read(path) {
                Ok(bytes) => String::from_utf8(bytes)
                    .map(|text| Some(Zeroizing::new(text)))
                    .map_err(|_| StoreError::Encoding("the credential is not UTF-8".to_owned())),
                Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(None),
                Err(source) => Err(StoreError::Io {
                    path: path.clone(),
                    source,
                }),
            },
            CredentialStore::Sealed(file) => match file.load()? {
                Some(bytes) => String::from_utf8(bytes.to_vec())
                    .map(|text| Some(Zeroizing::new(text)))
                    .map_err(|_| StoreError::Encoding("the credential is not UTF-8".to_owned())),
                None => Ok(None),
            },
        }
    }

    pub fn save(&self, secret: &str) -> Result<(), StoreError> {
        match self {
            CredentialStore::Keyring { service, user } => Self::entry(service, user)?
                .set_password(secret)
                .map_err(|err| StoreError::Keyring(err.to_string())),
            CredentialStore::File(path) => write_secret_file(path, secret.as_bytes()),
            CredentialStore::Sealed(file) => file.save(secret.as_bytes()),
        }
    }

    pub fn delete(&self) -> Result<(), StoreError> {
        match self {
            CredentialStore::Keyring { service, user } => {
                match Self::entry(service, user)?.delete_credential() {
                    Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
                    Err(err) => Err(StoreError::Keyring(err.to_string())),
                }
            }
            CredentialStore::File(path) => match fs::remove_file(path) {
                Ok(()) => Ok(()),
                Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
                Err(source) => Err(StoreError::Io {
                    path: path.clone(),
                    source,
                }),
            },
            CredentialStore::Sealed(file) => file.delete(),
        }
    }
}
