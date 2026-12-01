use serde::{Deserialize, Serialize};

use coroom_transport::ServerTrust;

mod client;
mod error;
mod friends;
mod invite;
mod sign;
mod social;
mod storage;

pub use client::{api_error, normalize_fingerprint, runtime, trust_for};
pub use error::AccountError;
pub use friends::{FriendChange, FriendError};
pub use invite::invite;
pub use sign::{SignedIn, logout, resume, session, sign_in};
pub use social::{
    AvatarChangeError, accept_request, decline_request, devices, download_avatars, friend_id,
    list_friends, probe_server, remove_avatar, remove_friend, request_friend, revoke_device,
    upload_avatar, usage,
};
pub use storage::{AccountStorage, server_host};
pub use zeroize::Zeroizing;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Credentials {
    pub server: String,
    pub username: String,
    pub display_name: String,
    pub user_id: u64,
    pub token: String,
    pub expires_at: i64,
    #[serde(default)]
    pub trust_fingerprint: Option<String>,
    #[serde(default)]
    pub tcp_port: Option<u16>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ServerOptions {
    pub server: Option<String>,
    pub trust_fingerprint: Option<String>,
    pub tcp_port: Option<u16>,
}

#[derive(Debug, Clone)]
pub struct Session {
    pub credentials: Credentials,
    pub trust: ServerTrust,
}
