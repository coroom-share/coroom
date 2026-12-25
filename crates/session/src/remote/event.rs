mod display;
mod relay;
mod trouble;
mod warning;

pub use relay::RelayProblem;
pub use trouble::Trouble;
pub use warning::SessionWarning;

use std::net::SocketAddr;
use std::time::Duration;

use coroom_codec::Codec;
use coroom_transport::crypto::SafetyNumber;
use coroom_transport::nat::MappingReport;
use coroom_transport::proto::signal::{Activity, OwnRoom};
use coroom_transport::{CandidateReport, Path};

use super::{ChatImageId, ChatImageState, ChatLine, QualityLevel, RoomMember, audio};
use crate::{GuestId, Permissions, SessionError};

#[derive(Debug, Clone)]
pub enum SessionEvent {
    RoomCreated {
        code: String,
        fingerprint: String,
    },
    GuestJoined {
        guest: GuestId,
        user: u64,
        name: String,
        fingerprint: String,
        safety_number: SafetyNumber,
        permissions: Permissions,
    },
    GuestConnected {
        guest: GuestId,
        path: Path,
        remote: SocketAddr,
    },
    GuestLeft {
        guest: GuestId,
        kicked: bool,
    },
    Joined {
        host_name: String,
        host_fingerprint: String,
        safety_number: SafetyNumber,
    },
    Connected {
        path: Path,
        remote: SocketAddr,
    },
    QualityEstimate {
        rtt_ms: f64,
        level: QualityLevel,
    },
    PortMapping {
        report: MappingReport,
    },
    Candidates {
        guest: Option<GuestId>,
        candidates: Vec<CandidateReport>,
        relay_reason: Option<String>,
    },
    LinkProbe {
        guest: Option<GuestId>,
        kbps: u32,
        lost: u16,
        sent: u16,
    },
    Reconnecting {
        attempt: u32,
        of: u32,
        retry_in: Duration,
        reason: String,
    },
    Reconnected {
        path: Path,
    },
    EpochChanged {
        epoch: u64,
    },
    VideoCodec {
        codec: Codec,
        detail: String,
    },
    InputKeyReady {
        peer: u32,
    },
    Invited {
        from_user: u64,
        from_name: String,
        code: String,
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
    Activity {
        user: u64,
        activity: Activity,
    },
    OwnRooms(Vec<OwnRoom>),
    Presence {
        user: u64,
        online: bool,
    },
    Avatar {
        user: u64,
        avatar: Option<u64>,
    },
    RelayUnavailable(RelayProblem),
    Warning(SessionWarning),
    Audio(audio::AudioIssue),
    Members(Vec<RoomMember>),
    SourceLost,
    Sharing(bool),
    VideoStalled(bool),
    Trouble {
        trouble: Trouble,
        active: bool,
    },
    HandoffOffered,
    HandoffCancelled,
    HandoffReply {
        guest: GuestId,
        code: Option<String>,
    },
    MoveToRoom {
        code: String,
        host_name: String,
    },
    ChatMessage(ChatLine),
    ChatHistory {
        messages: Vec<ChatLine>,
    },
    ChatCleared,
    ChatImage {
        id: ChatImageId,
        state: ChatImageState,
    },
    ChatRejected {
        reason: String,
    },
    Ended(Option<SessionError>),
}
