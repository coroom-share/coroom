use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

use coroom_session::account as shared;
pub use coroom_session::account::{
    AccountError, AccountStorage, AvatarChangeError, Credentials, FriendChange, FriendError,
    ServerOptions, Session, SignedIn, Zeroizing, accept_request, api_error, decline_request,
    devices, download_avatars, friend_id, list_friends, normalize_fingerprint, probe_server,
    remove_friend, request_friend, revoke_device, runtime, server_host, trust_for, usage,
};
use coroom_transport::crypto::{CredentialStore, Identity, KeyringStore};

use crate::remote::{default_data_dir, load_identity};

mod store;
pub use store::*;

mod login;
pub use login::*;

mod friends;
pub use friends::*;

mod error_text;
pub use error_text::{account_text, friend_change_text, friend_text};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AccountOptions {
    pub server: Option<String>,
    pub trust_fingerprint: Option<String>,
    pub tcp_port: Option<u16>,
    pub data_dir: Option<PathBuf>,
    pub headless: bool,
}

impl AccountOptions {
    fn store(&self) -> AccountStore {
        AccountStore::new(self.data_dir.as_deref(), self.headless)
    }

    pub fn server_options(&self) -> ServerOptions {
        ServerOptions {
            server: self.server.clone(),
            trust_fingerprint: self.trust_fingerprint.clone(),
            tcp_port: self.tcp_port,
        }
    }
}

pub fn session(options: &AccountOptions) -> Result<Session, String> {
    shared::session(&options.store(), &options.server_options())
}

pub fn sign_in(
    account: &AccountOptions,
    username: &str,
    password: &str,
    device: &str,
    invitation: Option<(&str, Option<&str>)>,
) -> Result<SignedIn, AccountError> {
    shared::sign_in(
        &account.store(),
        &account.server_options(),
        username,
        password,
        device,
        invitation,
    )
}

pub fn resume(options: &AccountOptions) -> Result<(Session, SignedIn), AccountError> {
    shared::resume(&options.store(), &options.server_options())
}

pub fn upload_avatar(session: &Session, png: Vec<u8>) -> Result<Option<u64>, String> {
    shared::upload_avatar(session, png).map_err(avatar_change_text)
}

pub fn remove_avatar(session: &Session) -> Result<(), String> {
    shared::remove_avatar(session).map_err(avatar_change_text)
}

fn avatar_change_text(err: AvatarChangeError) -> String {
    match err {
        AvatarChangeError::TooManyChanges => t!("avatar-too-many-changes").to_owned(),
        AvatarChangeError::Other(text) => text,
    }
}

#[cfg(test)]
mod tests;
