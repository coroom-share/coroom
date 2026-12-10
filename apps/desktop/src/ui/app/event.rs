use super::*;

#[derive(Debug, Clone)]
pub enum Event {
    Probed {
        url: String,
        result: Result<ServerProbe, String>,
    },
    SignedIn(Result<AccountInfo, String>),
    NoSavedSession,
    SignedOut(Result<String, String>),
    Friends(Result<Friends, String>),
    FriendChanged(Result<String, String>),
    Devices(Result<Devices, String>),
    DeviceRevoked(Result<String, String>),
    Usage(Result<Usage, String>),
    Invited(Invitation),
    FriendRequested {
        from_user: u64,
        from_name: String,
    },
    AvatarPicked(Result<Option<std::path::PathBuf>, String>),
    AvatarChanged(Result<Option<u64>, String>),
    AvatarLoaded {
        version: u64,
        image: Result<coroom_ui::avatar::AvatarImage, avatars::Unavailable>,
    },
    Avatar {
        user: u64,
        avatar: Option<u64>,
    },
    Presence {
        user: u64,
        online: bool,
    },
    Activity {
        user: u64,
        activity: Activity,
    },
    OwnRooms(Vec<OwnRoom>),
    JoinRequested {
        from_user: u64,
        from_name: String,
    },
    JoinDeclined {
        from_user: u64,
        from_name: String,
    },
    JoinRequestFailed {
        message: String,
    },
    ServerStatus {
        rtt_ms: Option<f64>,
        online: bool,
    },
    Doctor(Vec<String>),
    AudioDevices(Result<Vec<AudioDevice>, AudioError>),
    HandedOver(Result<String, String>),
    MicLevel(Result<f32, MicTestError>),
    AudioDeviceSwitched {
        input: bool,
        device: Option<String>,
        previous: Option<String>,
        result: Result<(), DeviceSwitchError>,
    },
    HostStarted(Result<Arc<VideoFeed>, String>),
    Host(SessionEvent),
    HostGuests(Vec<GuestStatus>, HostVoice),
    PreviewUnavailable,
    HostEnded(Option<String>),
    SourceSwitched(Result<(), String>),
    VideoChanged(Result<(), String>),
    GuestStarted(Result<Arc<VideoFeed>, String>),
    JoinFailed(coroom_session::remote::JoinFailure),
    Guest(SessionEvent),
    GuestStats(Box<guest::Stats>),
    GuestEnded(Option<GuestEnd>),
    UpdateChecked {
        result: Result<Option<Release>, String>,
        at: u64,
    },
    UpdateReport(Report),
    ProtocolRejected,
    ProtocolChecked {
        host: String,
        result: Result<u16, String>,
    },
    VideoSupport(VideoSupport),
    ShareOptions(host::ShareOptions),
    SharePicked(
        host::SourceChoice,
        Result<Option<coroom_session::capture::PickedShare>, String>,
    ),
    ShareRestoreToken(coroom_session::capture::ShareKind, Option<String>),
    Failed(String),
    ChatFailed(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioDevice {
    pub name: String,
    pub description: String,
    pub input: bool,
    pub default: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MicTest {
    pub mic: Option<String>,
    pub speaker: Option<String>,
    pub hear: bool,
    pub gain: f32,
    pub noise: coroom_session::audio::processing::NoiseQuality,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MicTestError {
    Mic(AudioError),
    Speaker(AudioError),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HostVoice {
    pub enabled: bool,
    pub mic_muted: bool,
    pub talkers: Vec<u32>,
}
