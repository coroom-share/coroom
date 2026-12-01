use std::fmt;
use std::path::PathBuf;

#[derive(Debug)]
pub enum ServerError {
    MissingSetting(&'static str),
    Config(String),
    Database(String),
    IncompleteSelfSigned(PathBuf),
    Pem(PathBuf, String),
    Tls(String),
    Io {
        action: &'static str,
        target: String,
        source: std::io::Error,
    },
}

impl ServerError {
    pub(crate) fn io(
        action: &'static str,
        target: impl fmt::Debug,
        source: std::io::Error,
    ) -> Self {
        ServerError::Io {
            action,
            target: format!("{target:?}"),
            source,
        }
    }
}

impl fmt::Display for ServerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ServerError::MissingSetting(name) => {
                write!(f, "{name} is missing and required by the chosen TLS mode")
            }
            ServerError::Config(reason) => write!(f, "invalid configuration: {reason}"),
            ServerError::Database(reason) => write!(f, "database: {reason}"),
            ServerError::IncompleteSelfSigned(missing) => write!(
                f,
                "{missing:?} is missing: delete the other self-signed certificate file to \
                 regenerate it, or restore the missing one"
            ),
            ServerError::Pem(path, reason) => write!(f, "could not read {path:?}: {reason}"),
            ServerError::Tls(reason) => write!(f, "invalid TLS configuration: {reason}"),
            ServerError::Io {
                action,
                target,
                source,
            } => write!(f, "could not {action} {target}: {source}"),
        }
    }
}

impl std::error::Error for ServerError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            ServerError::Io { source, .. } => Some(source),
            _ => None,
        }
    }
}
