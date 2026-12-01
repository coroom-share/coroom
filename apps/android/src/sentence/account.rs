use coroom_session::account::{AccountError, FriendChange, FriendError};

use super::{Failure, Sentence};

pub fn account(err: &AccountError) -> Sentence {
    match err {
        AccountError::Unreachable(_) => Sentence::new("error_server_unreachable"),
        AccountError::Certificate(_) => Sentence::logged("error_certificate"),
        AccountError::InvalidAddress(_) => Sentence::new("error_address"),
        AccountError::Credentials => Sentence::new("error_credentials"),
        AccountError::TooManyAttempts => Sentence::new("error_too_many_attempts"),
        AccountError::NameTaken => Sentence::new("error_name_taken"),
        AccountError::Invitation => Sentence::new("error_invitation"),
        AccountError::Server(_) => Sentence::logged("error_server_failed"),
        AccountError::Local(_) => Sentence::logged("error_saved_account"),
    }
}

pub fn friend(err: &FriendError) -> Sentence {
    match err {
        FriendError::NoSuchUser => Sentence::new("error_no_such_user"),
        FriendError::NoSuchRequest => Sentence::new("error_no_such_request"),
        FriendError::NotFriends => Sentence::new("error_not_friends"),
        FriendError::Account(err) => account(err),
    }
}

pub fn friend_change(change: &FriendChange) -> Sentence {
    match change {
        FriendChange::Befriended(name) => Sentence::new("friend_befriended").with(name.as_str()),
        FriendChange::Requested(name) => Sentence::new("friend_requested").with(name.as_str()),
        FriendChange::Withdrawn => Sentence::new("friend_withdrawn"),
        FriendChange::Removed => Sentence::new("friend_removed"),
    }
}

impl From<AccountError> for Failure {
    fn from(err: AccountError) -> Self {
        Failure::new(account(&err), err.to_string())
    }
}

impl From<FriendError> for Failure {
    fn from(err: FriendError) -> Self {
        Failure::new(friend(&err), err.to_string())
    }
}
