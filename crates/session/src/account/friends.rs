use std::fmt;

use coroom_transport::TransportError;

use super::AccountError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FriendChange {
    Befriended(String),
    Requested(String),
    Withdrawn,
    Removed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FriendError {
    NoSuchUser,
    NoSuchRequest,
    NotFriends,
    Account(AccountError),
}

impl From<TransportError> for FriendError {
    fn from(err: TransportError) -> Self {
        match &err {
            TransportError::Api { code, .. } => match code.as_str() {
                "user_not_found" => FriendError::NoSuchUser,
                "not_found" => FriendError::NoSuchRequest,
                "not_friends" => FriendError::NotFriends,
                _ => FriendError::Account(err.into()),
            },
            _ => FriendError::Account(err.into()),
        }
    }
}

impl From<String> for FriendError {
    fn from(what: String) -> Self {
        FriendError::Account(AccountError::Local(what))
    }
}

impl fmt::Display for FriendChange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FriendChange::Befriended(name) => write!(f, "You and {name} are now friends"),
            FriendChange::Requested(name) => write!(f, "Request sent to {name}"),
            FriendChange::Withdrawn => f.write_str("Request withdrawn"),
            FriendChange::Removed => f.write_str("You are no longer friends"),
        }
    }
}

impl fmt::Display for FriendError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FriendError::NoSuchUser => f.write_str("that user does not exist"),
            FriendError::NoSuchRequest => f.write_str("that friend request does not exist"),
            FriendError::NotFriends => f.write_str("that user is not on your friends list"),
            FriendError::Account(err) => write!(f, "{err}"),
        }
    }
}

impl std::error::Error for FriendError {}

impl From<FriendChange> for String {
    fn from(change: FriendChange) -> Self {
        change.to_string()
    }
}

impl From<FriendError> for String {
    fn from(err: FriendError) -> Self {
        err.to_string()
    }
}
