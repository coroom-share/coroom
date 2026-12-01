use std::net::SocketAddr;

use serde::{Deserialize, Serialize};

use super::{Activity, ErrorCode, PeerId, UserId};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SignalMessage {
    Auth {
        protocol_version: u16,
        token: String,
        device_pk: [u8; 32],
    },
    CreateRoom {
        identity_pk: [u8; 32],
        name: String,
    },
    RoomCreated {
        code: String,
    },
    JoinRoom {
        code: String,
        identity_pk: [u8; 32],
        key_package: Vec<u8>,
    },
    Joined {
        room_id: u64,
        host_pk: [u8; 32],
        your_peer_id: PeerId,
        host_user: UserId,
        host_name: String,
        host_avatar: Option<u64>,
    },
    PeerJoined {
        peer_id: PeerId,
        identity_pk: [u8; 32],
        key_package: Vec<u8>,
        user: UserId,
        name: String,
        avatar: Option<u64>,
        device: Option<String>,
    },
    PeerLeft {
        peer_id: PeerId,
    },
    Candidates {
        from_peer: PeerId,
        to_peer: PeerId,
        addrs: Vec<SocketAddr>,
    },
    Observed {
        addr: SocketAddr,
    },
    Mls {
        from_peer: PeerId,
        to_peer: Option<PeerId>,
        payload: Vec<u8>,
    },
    RelayToken {
        token: Vec<u8>,
        max_kbps: u32,
    },
    Kick {
        peer_id: PeerId,
    },
    Invite {
        to_user: UserId,
        code: String,
    },
    Invited {
        from_user: UserId,
        from_name: String,
        code: String,
    },
    Presence {
        user: UserId,
        online: bool,
    },
    Activity {
        user: UserId,
        activity: Activity,
    },
    JoinRequest {
        to_user: UserId,
    },
    JoinRequested {
        from_user: UserId,
        from_name: String,
    },
    JoinDecline {
        to_user: UserId,
    },
    JoinDeclined {
        from_user: UserId,
        from_name: String,
    },
    QuotaExceeded {
        message: String,
    },
    RelayDisabled,
    Error {
        code: ErrorCode,
        message: String,
    },
    Avatar {
        user: UserId,
        avatar: Option<u64>,
    },
    FriendRequested {
        from_user: UserId,
        from_name: String,
    },
    OwnRooms {
        rooms: Vec<OwnRoom>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OwnRoom {
    pub code: String,
    pub device: String,
}
