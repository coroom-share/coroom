use std::fmt;

use coroom_transport::TransportError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AccountError {
    Unreachable(String),
    Certificate(String),
    InvalidAddress(String),
    Credentials,
    TooManyAttempts,
    NameTaken,
    Invitation,
    Server(String),
    Local(String),
}

impl From<TransportError> for AccountError {
    fn from(err: TransportError) -> Self {
        match err {
            TransportError::Api { code, message, .. } => match code.as_str() {
                "invalid_credentials" | "unauthorized" => AccountError::Credentials,
                "too_many_attempts" | "too_many_requests" => AccountError::TooManyAttempts,
                "username_taken" => AccountError::NameTaken,
                "invalid_invitation" | "invitations_disabled" => AccountError::Invitation,
                _ => AccountError::Server(format!("{code}: {message}")),
            },
            TransportError::Tls(what) => AccountError::Certificate(what),
            TransportError::InvalidUrl(what) => AccountError::InvalidAddress(what),
            other @ (TransportError::Io(_)
            | TransportError::Connect(_)
            | TransportError::Connection(_)
            | TransportError::Timeout(_)
            | TransportError::Closed
            | TransportError::Unreachable) => AccountError::Unreachable(other.to_string()),
            other => AccountError::Server(other.to_string()),
        }
    }
}

impl From<String> for AccountError {
    fn from(what: String) -> Self {
        AccountError::Local(what)
    }
}

impl fmt::Display for AccountError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AccountError::Unreachable(what) => write!(f, "could not reach the server: {what}"),
            AccountError::Certificate(what) => write!(f, "server certificate: {what}"),
            AccountError::InvalidAddress(what) => write!(f, "invalid server address: {what}"),
            AccountError::Credentials => f.write_str("the server refused the name or password"),
            AccountError::TooManyAttempts => f.write_str("too many attempts"),
            AccountError::NameTaken => f.write_str("that user name is taken"),
            AccountError::Invitation => f.write_str("the invitation is not valid"),
            AccountError::Server(what) => write!(f, "the server answered: {what}"),
            AccountError::Local(what) => f.write_str(what),
        }
    }
}

impl std::error::Error for AccountError {}

impl From<AccountError> for String {
    fn from(err: AccountError) -> Self {
        err.to_string()
    }
}
