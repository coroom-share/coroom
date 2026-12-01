use coroom_session::account::{AccountError, FriendChange, FriendError};

pub fn account_text(err: &AccountError) -> String {
    tracing::warn!(error = %err, "account");
    let path = || crate::logging::log_path().display().to_string();
    match err {
        AccountError::Unreachable(_) => t!("error-server-unreachable").to_owned(),
        AccountError::Certificate(_) => t!("error-certificate", path = path()),
        AccountError::InvalidAddress(_) => t!("error-address").to_owned(),
        AccountError::Credentials => t!("error-credentials").to_owned(),
        AccountError::TooManyAttempts => t!("error-too-many-attempts").to_owned(),
        AccountError::NameTaken => t!("error-name-taken").to_owned(),
        AccountError::Invitation => t!("error-invitation").to_owned(),
        AccountError::Server(_) => t!("error-server-failed", path = path()),
        AccountError::Local(_) => t!("error-saved-account", path = path()),
    }
}

pub fn friend_text(err: &FriendError) -> String {
    match err {
        FriendError::NoSuchUser => t!("error-no-such-user").to_owned(),
        FriendError::NoSuchRequest => t!("error-no-such-request").to_owned(),
        FriendError::NotFriends => t!("error-not-friends").to_owned(),
        FriendError::Account(err) => account_text(err),
    }
}

pub fn friend_change_text(change: &FriendChange) -> String {
    match change {
        FriendChange::Befriended(name) => t!("home-friend-befriended", name = name),
        FriendChange::Requested(name) => t!("home-friend-requested", name = name),
        FriendChange::Withdrawn => t!("home-friend-withdrawn").to_owned(),
        FriendChange::Removed => t!("home-friend-removed").to_owned(),
    }
}
