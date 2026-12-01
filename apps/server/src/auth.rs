mod names;
mod password;
mod state;
mod token;

use std::time::Duration;

pub use names::{clean_device_name, validate_display_name, validate_username};
pub use password::{dummy_verify, hash_password, validate_password, verify_password};
pub use state::{Action, AuthState, PendingChallenge};
pub use token::{
    constant_time_eq, invitation_hash, new_invitation_code, new_token, normalize_invitation_code,
    random_bytes, sha256, token_hash,
};

pub const SESSION_TTL: Duration = Duration::from_secs(30 * 24 * 3600);

pub const WEB_SESSION_TTL: Duration = Duration::from_secs(12 * 3600);

pub const CHALLENGE_TTL: Duration = Duration::from_secs(60);

pub const INVITATION_TTL_HOURS: u32 = 72;

pub const INVITATION_MAX_HOURS: u32 = 720;

pub const MAX_FAILURES: usize = 5;

pub const FAILURE_WINDOW: Duration = Duration::from_secs(60);

pub const MAX_FRIEND_REQUESTS: usize = 10;

pub const MAX_AVATAR_CHANGES: usize = 10;
