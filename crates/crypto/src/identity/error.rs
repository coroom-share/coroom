use std::fmt;
use std::io;
use std::path::PathBuf;

#[derive(Debug)]
pub enum IdentityError {
    Random(getrandom::Error),
    Pkcs8(String),
    InvalidPublicKey,
    Store(StoreError),
}

impl fmt::Display for IdentityError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            IdentityError::Random(err) => write!(f, "could not get system randomness: {err}"),
            IdentityError::Pkcs8(err) => write!(f, "invalid PKCS#8 key: {err}"),
            IdentityError::InvalidPublicKey => f.write_str("invalid Ed25519 public key"),
            IdentityError::Store(err) => write!(f, "identity store: {err}"),
        }
    }
}

impl std::error::Error for IdentityError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            IdentityError::Random(err) => Some(err),
            IdentityError::Store(err) => Some(err),
            IdentityError::Pkcs8(_) | IdentityError::InvalidPublicKey => None,
        }
    }
}

impl From<StoreError> for IdentityError {
    fn from(err: StoreError) -> Self {
        IdentityError::Store(err)
    }
}

#[derive(Debug)]
pub enum StoreError {
    Io { path: PathBuf, source: io::Error },
    Keyring(String),
    Encoding(String),
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StoreError::Io { path, source } => {
                write!(f, "could not access {}: {source}", path.display())
            }
            StoreError::Keyring(err) => write!(f, "the system keyring failed: {err}"),
            StoreError::Encoding(err) => write!(f, "the stored identity is damaged: {err}"),
        }
    }
}

impl std::error::Error for StoreError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            StoreError::Io { source, .. } => Some(source),
            StoreError::Keyring(_) | StoreError::Encoding(_) => None,
        }
    }
}
