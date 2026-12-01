use serde::{Deserialize, Serialize};

mod account;
mod admin;
mod friends;

pub use account::{
    Device, Devices, LoginChallenge, LoginComplete, LoginRequest, Me, RedeemRequest, SessionToken,
    SetupRequest, SetupStatus, User,
};
pub use admin::{
    AdminUsage, AdminUser, CreateInvitation, CreateUser, CreatedInvitation, Invitation, RoomInfo,
    Rooms, SetPassword, Settings, UpdateUser, UserUsage,
};
pub use friends::{AddFriend, AddFriendResult, DayUsage, Friend, FriendRequest, Friends, Usage};

pub const API_PREFIX: &str = "/api/v1";

pub const MIN_PASSWORD_LEN: usize = 12;

pub const MAX_PASSWORD_LEN: usize = 256;

pub const AVATAR_SIDE_MAX: u32 = 256;

pub const AVATAR_SIDE_MIN: u32 = 16;

pub const AVATAR_MAX_BYTES: usize = 320 * 1024;

pub const AVATAR_CONTENT_TYPE: &str = "image/png";

pub fn avatar_version(sha256: &[u8; 32]) -> u64 {
    let mut first = [0u8; 8];
    first.copy_from_slice(&sha256[..8]);
    u64::from_be_bytes(first) >> 11
}

pub fn avatar_path(user: u64) -> String {
    format!("/users/{user}/avatar")
}

pub fn challenge_message(server_host: &str, challenge: &[u8]) -> Vec<u8> {
    [server_host.as_bytes(), challenge].concat()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApiError {
    pub error: String,
    pub message: String,
}
