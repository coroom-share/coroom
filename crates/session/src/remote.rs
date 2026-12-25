pub mod audio;
pub mod chat;
mod guest;
mod host;
pub mod input;
pub mod negotiate;
pub mod wire;

mod command;
mod config;
mod core_state;
mod event;
mod host_control;
mod limits;
mod network;
mod quality;
mod session;
mod status;
mod video;

pub use audio::{AudioControl, GuestAudio, HostAudio, TalkMode, VoiceInput, talker_label};
pub use chat::{
    CHAT_RATE_MESSAGES, CHAT_RATE_WINDOW, ChatAuthor, ChatError, ChatImageFailure, ChatImageFormat,
    ChatImageId, ChatImageState, ChatLine, ChatPicture, ChatPreview,
};
pub use config::RemoteConfig;
pub use coroom_transport::proto::control::PadState as HostPadState;
pub use coroom_transport::{CandidateClass, CandidateOutcome, CandidateReport};
pub use event::{RelayProblem, SessionEvent, SessionWarning, Trouble};
pub use guest::JoinFailure;
pub use host_control::{HostControl, MoveWaiter};
pub use input::{GuestInput, PadReport, eis_provider};
pub use limits::{
    CAPABILITIES_TIMEOUT, CURSOR_DATAGRAM_FRESH, CURSOR_PERIOD, CURSOR_STREAM_PERIOD,
    GUEST_FRAME_INTERVAL, MAX_RECONNECT_ATTEMPTS, MEDIA_WATCHDOG, QUALITY_PING_PERIOD,
    QUALITY_PROBE, RATE_PERIOD, RECONNECT_BASE_DELAY, REPLY_TIMEOUT, SOURCE_START_DEADLINE,
    UNLIMITED_KBPS, min_kbps, reconnect_delay, start_kbps,
};
pub use negotiate::{GuestCapabilities, choose_codec};
pub use network::input_key_check;
pub use quality::{QualityLevel, TYPICAL_PIPELINE_MS};
pub use session::RemoteSession;
pub use status::{GuestPad, GuestStatus, PadTransport, RoomMember, permissions_label};
pub use video::VideoChange;

pub(crate) use command::Command;
pub(crate) use core_state::{Core, lock};
pub(crate) use network::{
    advertised_candidates, mapping_report, start_port_mapping, watch_port_mapping,
};
pub(crate) use session::Started;
