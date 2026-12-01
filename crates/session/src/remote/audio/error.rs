use coroom_audio::AudioError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeviceSwitchError {
    NotRunning,
    Open(AudioError),
    Incompatible,
    Timeout,
}

impl std::fmt::Display for DeviceSwitchError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotRunning => f.write_str("the room does not use that device"),
            Self::Open(err) => write!(f, "could not open: {err}"),
            Self::Incompatible => f.write_str("the new output works differently"),
            Self::Timeout => f.write_str("the room audio did not answer in time"),
        }
    }
}

impl std::error::Error for DeviceSwitchError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AudioIssue {
    MicUnavailable(AudioError),
    MicLost(AudioError),
    SpeakerUnavailable(AudioError),
    SpeakerLost(AudioError),
}

impl std::fmt::Display for AudioIssue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::MicUnavailable(err) => write!(f, "no microphone: {err}"),
            Self::MicLost(err) => write!(f, "the microphone stopped: {err}"),
            Self::SpeakerUnavailable(err) => write!(f, "no audio output: {err}"),
            Self::SpeakerLost(err) => write!(f, "the audio output stopped: {err}"),
        }
    }
}
