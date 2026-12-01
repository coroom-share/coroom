use super::*;

#[derive(Debug, Clone)]
pub enum Message {
    Navigate(Page),
    Tick,
    Shortcut(Shortcut),
    FullscreenChanged(bool),
    PointerMoved,
    CloseDialog,
    ConfirmDialog,
    DismissToast(u64),
    Copy(String),
    OpenUrl(String),
    System(SystemAppearance),
    SignOut,
    SwitchServer,
    Login(login::Msg),
    Home(home::Msg),
    Friends(friends::Msg),
    Host(host::Msg),
    Guest(guest::Msg),
    Settings(settings_screen::Msg),
    Controllers(controllers::Msg),
    Readiness(readiness::Msg),
    Account(account::Msg),
    Avatar(avatars::Msg),
    Diagnostics(diagnostics::Msg),
    Chat(chat::Msg),
    Update(updates::Msg),
    WindowFocused(bool),
    WindowOccluded(bool),
    Event(Event),
}

#[derive(Debug, Clone, PartialEq)]
pub struct HostRequest {
    pub source: host::SourceChoice,
    pub share: coroom_session::capture::ShareChoice,
    pub input_token: Option<String>,
    pub audio: coroom_session::audio::GameCapture,
    pub voice: bool,
    pub guests_muted: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Toast {
    pub id: u64,
    pub tone: Tone,
    pub text: String,
    pub shown_at: Instant,
    pub leaving_at: Option<Instant>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Dialog {
    RemoveFriend {
        user: u64,
        name: String,
    },
    Kick {
        guest: GuestId,
        name: String,
    },
    StopSharing,
    Leave,
    SignOut,
    QuitWhileHosting,
    QuitWhileGuest,
    SwitchServerWhileHosting,
    ForgetServer {
        url: String,
        host: String,
    },
    RevokeDevice {
        device: u64,
        name: String,
    },
    SessionEnded {
        title: String,
        text: String,
    },
    OfferHandoff {
        guest: GuestId,
        name: String,
    },
    HandoffOffered {
        host: String,
    },
    SafetyNumber {
        name: String,
        fingerprint: String,
        number: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuestEnd {
    pub kind: EndKind,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndKind {
    Removed,
    RoomClosed,
    Network,
    Other,
}

impl GuestEnd {
    pub fn other(text: impl Into<String>) -> Self {
        Self {
            kind: EndKind::Other,
            text: text.into(),
        }
    }
}

impl From<SessionError> for GuestEnd {
    fn from(err: SessionError) -> Self {
        let kind = match &err {
            SessionError::Removed => EndKind::Removed,
            SessionError::RoomClosed => EndKind::RoomClosed,
            SessionError::Network(_) => EndKind::Network,
            _ => EndKind::Other,
        };
        Self {
            kind,
            text: err.to_string(),
        }
    }
}
