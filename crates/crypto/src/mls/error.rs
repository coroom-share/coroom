use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MlsError {
    Malformed(String),
    InvalidKeyPackage(String),
    CredentialMismatch,
    AlreadyMember,
    UnknownMember(u32),
    CannotRemoveSelf,
    UnauthorizedCommit { sender: Option<u32> },
    NotAWelcome,
    Unsupported(&'static str),
    Inactive,
    Group(String),
}

impl fmt::Display for MlsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MlsError::Malformed(err) => write!(f, "malformed MLS message: {err}"),
            MlsError::InvalidKeyPackage(err) => write!(f, "invalid KeyPackage: {err}"),
            MlsError::CredentialMismatch => {
                f.write_str("the MLS credential does not match the signing identity key")
            }
            MlsError::AlreadyMember => f.write_str("that identity is already in the room"),
            MlsError::UnknownMember(leaf) => write!(f, "no member at leaf {leaf}"),
            MlsError::CannotRemoveSelf => f.write_str("the host cannot remove itself"),
            MlsError::UnauthorizedCommit { sender: Some(leaf) } => {
                write!(
                    f,
                    "commit rejected: sent by leaf {leaf}, which is not the host"
                )
            }
            MlsError::UnauthorizedCommit { sender: None } => {
                f.write_str("commit rejected: not sent by the host")
            }
            MlsError::NotAWelcome => f.write_str("expected an MLS Welcome message"),
            MlsError::Unsupported(what) => {
                write!(f, "MLS message not supported in the room: {what}")
            }
            MlsError::Inactive => f.write_str("you are no longer part of the room"),
            MlsError::Group(err) => write!(f, "the MLS group rejected the operation: {err}"),
        }
    }
}

impl std::error::Error for MlsError {}

pub(super) fn group_error(err: impl fmt::Debug) -> MlsError {
    MlsError::Group(format!("{err:?}"))
}
