use super::*;

#[derive(Debug, Clone)]
pub struct Room {
    pub code: Option<String>,
    pub fingerprint: String,
    pub codec: Option<String>,
    pub guests: Vec<GuestStatus>,
    pub paused: bool,
    pub preview: Arc<VideoFeed>,
    pub preview_unavailable: bool,
    pub relay: Option<String>,
    pub muted: BTreeSet<GuestId>,
    pub volumes: BTreeMap<GuestId, u8>,
    pub guests_muted: bool,
    pub voice: HostVoice,
    pub mute_pending: Option<bool>,
}

impl Room {
    pub fn volume(&self, id: GuestId) -> u8 {
        self.volumes
            .get(&id)
            .copied()
            .unwrap_or(DEFAULT_VOICE_VOLUME)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuestAction {
    Keyboard(bool),
    Pad(bool),
    Voice(bool),
    Safety,
    Handoff,
    Kick,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JoinRequest {
    pub user: u64,
    pub name: String,
    pub at: Instant,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Person {
    Me,
    Guest(GuestId),
}

#[derive(Debug, Clone)]
pub struct Fold(Reveal);

impl Default for Fold {
    fn default() -> Self {
        Self(Reveal::new(Motion::FULL, Token::Panel, false))
    }
}

impl Fold {
    pub fn is_open(&self) -> bool {
        self.0.is_shown()
    }

    pub(super) fn set(&mut self, open: bool, motion: Motion, at: Instant) {
        self.0.set_motion(motion);
        self.0.set(open, at);
    }

    pub(super) fn shown(&self, at: Instant) -> f32 {
        self.0.progress(at)
    }

    pub(super) fn animating(&self, at: Instant) -> bool {
        self.0.is_animating(at)
    }

    pub(super) fn at_rest(&self) -> Self {
        Self(Reveal::new(Motion::OFF, Token::Panel, self.is_open()))
    }
}

#[derive(Debug, Clone)]
pub struct LeavingGuest {
    pub status: GuestStatus,
    pub index: usize,
    pub since: Instant,
}

#[derive(Debug, Clone)]
pub struct LeavingRequest {
    pub request: JoinRequest,
    pub since: Instant,
}

#[derive(Debug, Clone, Default)]
pub struct RoomMotion {
    pub opened_at: Option<Instant>,
    pub code_at: Option<Instant>,
    pub copied_at: Option<Instant>,
    pub live_since: Option<Instant>,
    pub glow_at: Option<Instant>,
    pub live_ended: Option<Instant>,
    pub source: Fold,
    pub people: BTreeMap<Person, Fold>,
    pub arrived: BTreeMap<GuestId, Instant>,
    pub leaving: Vec<LeavingGuest>,
    pub requests_leaving: Vec<LeavingRequest>,
    pub preset: Option<(QualityPreset, Instant)>,
    pub settled: Option<Instant>,
}

impl RoomMotion {
    pub(super) fn request_entered(&self, app: &App, at: Instant) -> f32 {
        if self.settled.is_some_and(|settled| at <= settled) {
            1.0
        } else {
            progress(app, at, Token::Panel, Duration::ZERO)
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Takeover {
    #[default]
    None,
    Opening,
    Replied(String),
    Withdrawn,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sharing {
    pub mode: ShareMode,
    pub target: Option<CaptureTarget>,
    pub picked: Option<PickedShare>,
}

impl Sharing {
    pub(super) fn same(&self, other: &Sharing) -> bool {
        let targets = match (&self.target, &other.target) {
            (Some(a), Some(b)) => same_target(a, b),
            (None, None) => true,
            _ => false,
        };
        self.mode.source() == other.mode.source() && targets && self.picked == other.picked
    }
}
