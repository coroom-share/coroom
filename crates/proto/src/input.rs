use std::time::Duration;

mod error;
mod event;
mod packet;
mod pad;
mod pad_note;
mod state;
mod wire;

pub use error::InputWireError;
pub use event::{EventClass, GamepadAxis, GamepadButton, GamepadKind, InputEvent, MouseButton};
pub use packet::{InputMessage, InputPacket, InputPacketRef, MAX_PACKET_BYTES};
pub use pad::{GamepadDevice, GamepadTransport, PadData};
pub use pad_note::PadNote;
pub use state::{GamepadState, InputState};
pub use wire::{
    StreamFrames, datagram_header, is_input_datagram, parse_datagram, parse_stream_preamble,
    seq_after, stream_frame, stream_preamble,
};

pub const DATAGRAM_HEADER_LEN: usize = 8;

pub const STREAM_PREAMBLE_LEN: usize = 5;

pub const STREAM_VERSION: u8 = 1;

pub const MAX_STREAM_FRAME: usize = 16 * 1024;

pub const MAX_EVENTS: usize = 64;

pub const MAX_PRESSED_KEYS: usize = 32;

pub const DEFAULT_GAMEPAD_SLOTS: u8 = 4;

pub const MAX_GAMEPAD_SLOTS: u8 = 8;

pub const WHEEL_NOTCH: i32 = 120;

pub const MAX_PADS: usize = 16;

pub const MAX_PAD_NAME: usize = 128;

pub const MAX_FEATURES: usize = 32;

pub const MAX_FEATURE_BYTES: usize = 8 * 1024;

pub const KEEPALIVE_PRESSED: Duration = Duration::from_millis(100);

pub const KEEPALIVE_IDLE: Duration = Duration::from_millis(500);

pub const STALE_KEEPALIVES: u32 = 10;

pub const STALE_AFTER: Duration = KEEPALIVE_PRESSED.saturating_mul(STALE_KEEPALIVES);
