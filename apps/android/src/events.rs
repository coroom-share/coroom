use coroom_session::lobby::LobbyEvent;
use coroom_session::remote::{QualityLevel, SessionEvent};
use coroom_transport::proto::signal::{Activity, OwnRoom, SignalMessage};
use coroom_transport::quic::Path;
use serde::Serialize;

use crate::sentence::{self, Sentence};

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum UiEvent {
    ServerStatus {
        online: bool,
        rtt_ms: Option<f64>,
    },
    Invited {
        from_user: u64,
        from_name: String,
        code: String,
    },
    Presence {
        user: u64,
        online: bool,
    },
    Activity {
        user: u64,
        activity: &'static str,
    },
    OwnRooms {
        rooms: Vec<OwnRoom>,
    },
    Avatar {
        user: u64,
        avatar: Option<u64>,
    },
    JoinRequested {
        from_user: u64,
        from_name: String,
    },
    JoinDeclined {
        from_user: u64,
        from_name: String,
    },
    FriendRequested {
        from_user: u64,
        from_name: String,
    },
    JoinRequestFailed {
        message: Option<String>,
    },
    Joined {
        host_name: String,
        safety_number: String,
    },
    Connected {
        relayed: bool,
    },
    Quality {
        rtt_ms: f64,
        level: &'static str,
    },
    Reconnecting {
        attempt: u32,
        of: u32,
        retry_in_ms: u64,
        reason: String,
    },
    Reconnected {
        relayed: bool,
    },
    Trouble {
        kind: &'static str,
        active: bool,
    },
    VideoCodec {
        codec: String,
        detail: String,
    },
    Members {
        members: Vec<Member>,
    },
    Chat(Chat),
    ChatHistory {
        messages: Vec<Chat>,
    },
    ChatCleared,
    ChatRejected {
        reason: String,
    },
    MoveToRoom {
        code: String,
        host_name: String,
    },
    Warning {
        sentence: Sentence,
    },
    JoinProgress {
        step: &'static str,
        done: bool,
    },
    PadState {
        slot: u8,
        pad: Option<String>,
        connected: usize,
        raw: Option<bool>,
        host: Option<&'static str>,
        note: Option<Sentence>,
    },
    Permissions {
        keyboard_mouse: bool,
        gamepad_slot: Option<u8>,
    },
    Rumble {
        device_id: i32,
        slot: u8,
        strong: u16,
        weak: u16,
    },
    Ended {
        error: Option<Sentence>,
    },
    Update(crate::update::UpdateView),
    UpdateInstall {
        path: String,
    },
    ProtocolMismatch {
        host: String,
        kind: &'static str,
        server: u16,
        client: u16,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Member {
    pub guest: u32,
    pub user: u64,
    pub name: String,
    pub avatar: Option<u64>,
    pub you: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Chat {
    pub guest: u32,
    pub name: String,
    pub text: String,
    pub at_unix_ms: u64,
    pub own: bool,
}

impl From<&coroom_session::remote::ChatLine> for Chat {
    fn from(line: &coroom_session::remote::ChatLine) -> Self {
        Chat {
            guest: line.author.guest,
            name: line.author.name.clone(),
            text: line.text.clone(),
            at_unix_ms: line.at_unix_ms,
            own: line.own,
        }
    }
}

mod convert;
mod trouble;

pub use convert::{from_lobby, from_session};

#[cfg(test)]
mod tests;
