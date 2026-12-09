use super::*;

#[derive(Debug, Clone, Default)]
pub struct State {
    pub page: SettingsPage,
    pub devices: Load<Devices>,
    pub doctor: Load<Vec<String>>,
    pub audio_devices: Load<Vec<AudioDevice>>,
    pub audio_refreshing: bool,
    pub audio_answered_at: Option<Instant>,
    pub audio_updated_at: Option<Instant>,
    pub audio_error: Option<AudioError>,
    pub capturing: Option<Capture>,
    pub port: Option<String>,
    pub port_error: Option<String>,
    pub sound_picking: Option<SoundEvent>,
    pub sound_error: Option<(SoundEvent, String)>,
    pub mic_test: Option<f32>,
    pub mic_test_hear: bool,
    pub mic_test_hearing: bool,
    pub mic_test_error: Option<String>,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Page(SettingsPage),
    ReloadDevices,
    Revoke { id: u64, name: String },
    ForceRelay(bool),
    PortMapping(bool),
    Port(String),
    Peer(usize),
    Speaker(Choice<Option<String>>),
    Microphone(Choice<Option<String>>),
    HostVoice(bool),
    PushToTalk(bool),
    NoiseSuppression(bool),
    NoiseQuality(NoiseQuality),
    GuestsMuted(bool),
    Tone(SoundEvent, Choice<ToneOption>),
    SoundPicked(SoundEvent, Result<Option<PathBuf>, String>),
    TestSound(SoundEvent),
    NotificationVolume(u8),
    NotificationVolumeDone,
    InterfaceVolume(u8),
    InterfaceVolumeDone,
    PreviewCue(coroom_ui::sound::Cue),
    ForgetSharePermission,
    ChatNotifications(bool),
    ChatBubbles(bool),
    MicTest(bool),
    MicTestHear(bool),
    MicVolume(u8),
    MicVolumeDone,
    TalkingOverlay(bool),
    GameVolume(u8),
    GameVolumeDone,
    Vsync(bool),
    SoftwareDecoder(bool),
    InterfaceSounds(bool),
    PadAuto,
    PreferredSlot(Choice<u8>),
    Capture(Capture),
    KeyCaptured(String),
    CancelCapture,
    ResetShortcuts,
    Theme(ThemeChoice),
    Accent(String),
    Motion(MotionChoice),
    CheckUpdates,
    UpdateChecks(bool),
    UpdateInterval(Choice<u32>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToneOption {
    Tone(Builtin),
    Off,
    File,
    Pick,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Choice<T> {
    pub value: T,
    pub label: String,
}

impl<T> std::fmt::Display for Choice<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.label)
    }
}

pub(super) fn choice<T>(value: T, label: impl Into<String>) -> Choice<T> {
    Choice {
        value,
        label: label.into(),
    }
}
