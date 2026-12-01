mod authenticate;
mod create;
mod deliver;
mod dispatch;
mod hub;
mod inner;
mod join;
mod members;
mod presence;
mod requests;
mod session;
mod state;
#[cfg(test)]
mod tests;

use std::time::Duration;

use coroom_transport::proto::signal::{
    ErrorCode, ROOM_CODE_ALPHABET, ROOM_CODE_LEN, SignalMessage,
};

pub use hub::Hub;

pub const SIGNAL_PATH: &str = "/signal";

const AUTH_TIMEOUT: Duration = Duration::from_secs(10);

const SESSION_QUEUE: usize = 256;

const MAX_ROOM_NAME: usize = 64;

const DEV_NAME: &str = "development";

pub const MAX_SIGNAL_MESSAGE: usize = 256 * 1024;

pub const MAX_JOIN_FAILURES: usize = 10;

pub const JOIN_FAILURE_WINDOW: Duration = Duration::from_secs(60);

const JOIN_REQUEST_EVERY: Duration = Duration::from_secs(5);

const JOIN_REQUEST_TTL: Duration = Duration::from_secs(60);

pub const QUOTA_MESSAGE: &str = "the host used up their monthly server relay quota: the room \
                                 only works directly";

pub const RELAY_DISABLED_MESSAGE: &str = "the server has no relay: the room only works directly";

#[derive(Debug, Clone)]
pub struct HubConfig {
    pub dev_token: Option<String>,
    pub max_guests: u32,
    pub relay_enabled: bool,
}

impl HubConfig {
    pub fn new(max_guests: u32) -> Self {
        Self {
            dev_token: None,
            max_guests,
            relay_enabled: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoomSummary {
    pub id: u64,
    pub guests: usize,
    pub relay: bool,
}

type Rejection = (ErrorCode, String);

type Reply = Result<Vec<SignalMessage>, Rejection>;

fn error(code: ErrorCode, message: impl Into<String>) -> SignalMessage {
    SignalMessage::Error {
        code,
        message: message.into(),
    }
}

fn rejected(code: ErrorCode, message: impl Into<String>) -> Rejection {
    (code, message.into())
}

fn no_room(code: &str) -> Rejection {
    rejected(
        ErrorCode::RoomNotFound,
        format!("room {code} does not exist"),
    )
}

fn poisoned() -> Rejection {
    rejected(ErrorCode::Internal, "poisoned state")
}

fn random_code() -> Option<String> {
    let mut bytes = [0u8; ROOM_CODE_LEN];
    getrandom::fill(&mut bytes).ok()?;
    Some(
        bytes
            .iter()
            .map(|b| char::from(ROOM_CODE_ALPHABET[usize::from(b & 31)]))
            .collect(),
    )
}
