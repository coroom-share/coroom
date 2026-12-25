use crossbeam_channel as channel;

use std::sync::Arc;

use coroom_transport::proto::control::{ChatImage, PadState};

use super::VideoChange;
use crate::GuestId;

#[derive(Debug)]
pub(crate) enum Command {
    Kick(GuestId),
    Invite(u64),
    DeclineJoin(u64),
    PermissionsChanged(GuestId),
    GamepadMode {
        guest: GuestId,
        slot: u8,
        raw: bool,
    },
    GamepadStatus {
        guest: GuestId,
        slot: u8,
        state: PadState,
        note: Option<String>,
    },
    GamepadOutput {
        guest: GuestId,
        slot: u8,
        data: Vec<u8>,
    },
    GamepadRumble {
        guest: GuestId,
        slot: u8,
        rumble: coroom_input::Rumble,
    },
    Video(VideoChange),
    Reconnect,
    Chat(String),
    ChatImage {
        text: String,
        image: ChatImage,
        sealed: Arc<Vec<u8>>,
    },
    ChatClear,
    OfferHandoff(GuestId),
    CancelHandoff(GuestId),
    MoveToRoom {
        code: String,
        host_name: String,
        done: channel::Sender<()>,
    },
    Close,
}
