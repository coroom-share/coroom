use std::fmt;

use serde::{Deserialize, Serialize};

mod message;

pub use message::{OwnRoom, SignalMessage};

pub type PeerId = u32;

pub type UserId = u64;

pub const HOST_PEER_ID: PeerId = 0;

pub const ROOM_CODE_LEN: usize = 6;

pub const ROOM_CODE_ALPHABET: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

pub fn is_valid_room_code(code: &str) -> bool {
    code.len() == ROOM_CODE_LEN && code.bytes().all(|b| ROOM_CODE_ALPHABET.contains(&b))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ErrorCode {
    Unauthorized,
    ProtocolVersion,
    RoomNotFound,
    RoomFull,
    RoomClosed,
    PeerNotFound,
    Kicked,
    NotFriend,
    UserOffline,
    BadRequest,
    Internal,
}

impl fmt::Display for ErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            ErrorCode::Unauthorized => "unauthorized",
            ErrorCode::ProtocolVersion => "incompatible protocol version",
            ErrorCode::RoomNotFound => "the room does not exist",
            ErrorCode::RoomFull => "the room is full",
            ErrorCode::RoomClosed => "the room has been closed",
            ErrorCode::PeerNotFound => "the peer is not in the room",
            ErrorCode::Kicked => "the host kicked you out",
            ErrorCode::NotFriend => "you are not friends",
            ErrorCode::UserOffline => "the user is not connected",
            ErrorCode::BadRequest => "invalid request",
            ErrorCode::Internal => "internal server error",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Activity {
    #[default]
    Idle,
    Hosting,
    Playing,
}

impl Activity {
    pub const ALL: [Activity; 3] = [Activity::Idle, Activity::Hosting, Activity::Playing];
}
