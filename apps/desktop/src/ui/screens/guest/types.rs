use super::*;

#[derive(Debug, Clone, PartialEq)]
pub struct Stats {
    pub summary: LatencySummary,
    pub allowed: Allowed,
    pub mic_muted: bool,
    pub game_muted: bool,
    pub voice: bool,
    pub speaking: bool,
    pub audio_status: String,
    pub window_copies: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Connecting,
    Video,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Chat,
    People,
    Connection,
}

impl Tab {
    pub const ALL: [Tab; 3] = [Tab::Chat, Tab::People, Tab::Connection];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Notice {
    Immersive,
    Taken,
    Released,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Estimate {
    pub rtt_ms: f64,
    pub level: QualityLevel,
    pub at: Instant,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Reconnecting {
    pub attempt: u32,
    pub of: u32,
    pub at: Instant,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Pill {
    pub tone: Option<Tone>,
    pub reconnecting: bool,
    pub lead: String,
    pub route: Option<String>,
    pub relayed: bool,
    pub reason: Option<String>,
}

impl Pill {
    pub fn label(&self) -> String {
        let mut parts = vec![self.lead.clone()];
        parts.extend(self.route.clone());
        parts.extend(self.reason.clone());
        parts.join(" · ")
    }
}

#[derive(Debug, Clone)]
pub enum Msg {
    ToggleStats,
    TogglePeople,
    TogglePanel(Tab),
    ShowTab(Tab),
    ClosePanel,
    Hear(u32, bool),
    Volume(u32, u8),
    VolumeDone(u32),
    GameVolume(u8),
    GameVolumeDone,
    Pads(Vec<ConnectedPad>, PadLink),
    ChoosePad(PadChoice),
    PickPad(PadKey),
    SendPickedPad,
    OpenPadPicker,
    ClosePadPicker,
    ToggleSoundMenu,
    ToggleImmersive,
    ToggleMic,
    MicVolume(u8),
    MicVolumeDone,
    ToggleGame,
    ToggleVideo,
    ToggleFullscreen,
    Leave,
    DeclineHandoff,
    Cancel,
    JoinAgain,
    ToggleDevices,
    PressAlert,
    PickDevice(bool, String),
    Safety,
    Continue,
    ImmersiveChanged(bool),
    ForwardingChanged(bool),
}

pub(super) fn on(msg: Msg) -> Message {
    Message::Guest(msg)
}
