use super::*;

pub const INVITATION_TTL: Duration = Duration::from_secs(60);

pub(super) const INVITATIONS_SHOWN: usize = 3;

pub(super) const ONLINE_SHOWN: usize = 12;

pub(super) const ROOM_SEATS: usize = 5;

pub(super) const ROOM_SEAT: f32 = seat::ROW;

pub(super) const CODE_INPUT_ID: &str = "room-code";

pub(super) const CODE_INPUT_MAX: f32 = 280.0;

pub const CODE_INPUT_NARROWEST: f32 = 160.0;

pub const CODE_INPUT_PADDING: f32 = 14.0;

pub(super) const HERO_ROW_FROM: f32 = 840.0;

pub(super) const BLOCK_PADDING: Padding = Padding {
    top: space::M,
    right: space::M + space::XXS,
    bottom: space::M,
    left: space::M + space::XXS,
};

pub(super) const JOIN_HEADER: f32 = 24.0 + 2.0 + 18.0;

pub(super) const CODE_INPUT_HEIGHT: f32 = size::CONTROL;

pub(super) const SECTION_GAP: f32 = space::XL;

pub(super) const CODE_INPUT_TEXT: f32 = 22.0;

#[derive(Debug, Clone)]
pub struct Leaving {
    pub invitation: Invitation,
    pub received: Instant,
    pub since: Instant,
}

#[derive(Debug, Clone, Default)]
pub struct State {
    pub code: String,
    pub code_error: Option<String>,
    pub joining: Option<String>,
    pub join_failure: Option<coroom_session::remote::JoinFailure>,
    pub invited_at: HashMap<u64, Instant>,
    pub friends_updated: Option<Instant>,
    pub asked_at: HashMap<u64, Instant>,
    pub leaving: Vec<Leaving>,
    pub requests_seen: HashMap<u64, Instant>,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Code(String),
    Join,
    Accept(String),
    Ignore(u64),
    Share,
    Invite(u64),
    AskToJoin(u64),
    AddFriend,
}
