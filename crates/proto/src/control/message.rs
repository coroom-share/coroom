use serde::{Deserialize, Serialize};

use super::{
    Capabilities, Chroma, Codec, ColorSpace, Feedback, Hello, Member, PadState, SealedChat,
};
use crate::media::Track;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ControlMessage {
    Hello(Hello),
    Feedback(Feedback),
    Nack {
        track: Track,
        group: u32,
        missing: Vec<u16>,
    },
    KeyframeRequest {
        group: u32,
    },
    Ping {
        t: u64,
    },
    Pong {
        t: u64,
        t_recv: u64,
    },
    TargetBitrate {
        kbps: u32,
    },
    ProbeResult {
        train: u32,
        sent: u16,
        received: u16,
        bytes: u32,
        span_us: u32,
    },
    Bye,
    FrameTiming {
        track: Track,
        group: u32,
        captured_us: u64,
        encoded_us: u64,
        encrypted_us: u64,
        sent_us: u64,
    },
    Capabilities(Capabilities),
    CodecSelected {
        codec: Codec,
        width: u32,
        height: u32,
        fps: u32,
        chroma: Chroma,
        color: ColorSpace,
    },
    Cursor {
        x: i32,
        y: i32,
        visible: bool,
        shape_id: u64,
    },
    CursorShape {
        shape_id: u64,
        width: u16,
        height: u16,
        hotspot_x: u16,
        hotspot_y: u16,
        rgba: Vec<u8>,
    },
    InputPermissions {
        keyboard_mouse: bool,
        gamepad_slot: Option<u8>,
    },
    HostFrameSize {
        width: u32,
        height: u32,
    },
    InputReport {
        samples: u32,
        p50_us: u32,
        p95_us: u32,
        applied: u64,
        dropped: u64,
        queue_p50_us: u32,
        network_p50_us: u32,
        inject_p50_us: u32,
        repaired: u64,
    },
    AudioConfig {
        track: Track,
        sample_rate: u32,
        channels: u8,
        frame_ms: u8,
        bitrate: u32,
    },
    VoicePermission {
        allowed: bool,
    },
    VoiceState {
        guest: u32,
        speaking: bool,
    },
    GamepadMode {
        slot: u8,
        raw: bool,
    },
    GamepadOutput {
        slot: u8,
        data: Vec<u8>,
    },
    Members {
        members: Vec<Member>,
    },
    Chat(SealedChat),
    ChatHistory(SealedChat),
    ChatClear(SealedChat),
    Sharing {
        active: bool,
    },
    HandoffOffer,
    HandoffReply {
        code: Option<String>,
    },
    MoveToRoom {
        code: String,
        host_name: String,
    },
    HandoffCancel,
    GamepadRumble {
        slot: u8,
        strong: u16,
        weak: u16,
    },
    VideoPaused {
        paused: bool,
    },
    GamepadStatus {
        slot: u8,
        state: PadState,
        note: Option<String>,
    },
}
