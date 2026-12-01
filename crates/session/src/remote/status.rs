use std::net::SocketAddr;

use coroom_transport::crypto::SafetyNumber;
use coroom_transport::proto::input::PadNote;
use coroom_transport::{CandidateReport, Path};

use crate::latency::InputLatency;
use crate::{GuestId, Permissions};

pub fn permissions_label(permissions: &Permissions) -> String {
    let mut parts = Vec::new();
    if permissions.keyboard_mouse {
        parts.push("keyboard and mouse".to_owned());
    }
    if let Some(slot) = permissions.gamepad_slot {
        parts.push(format!("gamepad in slot {slot}"));
    }
    if permissions.voice {
        parts.push("voice".to_owned());
    }
    if parts.is_empty() {
        "view only".to_owned()
    } else {
        parts.join(", ")
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GuestStatus {
    pub guest: GuestId,
    pub user: u64,
    pub name: String,
    pub avatar: Option<u64>,
    pub public_key: [u8; 32],
    pub fingerprint: String,
    pub safety_number: SafetyNumber,
    pub permissions: Permissions,
    pub leaf: u32,
    pub path: Option<Path>,
    pub remote: Option<SocketAddr>,
    pub rtt_ms: Option<f64>,
    pub target_kbps: Option<u32>,
    pub link_kbps: Option<u32>,
    pub candidates: Vec<CandidateReport>,
    pub input_key: bool,
    pub input: InputLatency,
    pub gamepad: Option<GuestPad>,
    pub gamepad_problem: Option<String>,
    pub can_host: bool,
    pub device: Option<String>,
    pub video_paused: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PadTransport {
    Hid,
    XInput,
    Converted,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuestPad {
    pub name: String,
    pub vendor: u16,
    pub product: u16,
    pub transport: PadTransport,
    pub raw: bool,
    pub note: Option<PadNote>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoomMember {
    pub guest: u32,
    pub leaf: u32,
    pub name: String,
    pub user: u64,
    pub avatar: Option<u64>,
    pub you: bool,
}
