use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionWarning {
    NoVoice,
    NoVoiceProcessing,
    NoGameAudio,
    GameAudioMixed,
    GameAudioStopped,
    AudioFailed,
    InputDenied,
    InputFailed,
    PadNotCreated {
        who: String,
        slot: u8,
    },
    GuestInputDisabled {
        who: String,
    },
    HostKeyUnverified,
    InputKeyFailed,
    Encryption,
    ChatSendFailed,
    ChatClearFailed,
    SameIdentity {
        who: String,
    },
    GuestJoinFailed {
        who: String,
    },
    GuestUnreachable {
        who: String,
        relay: bool,
    },
    GuestConnectFailed {
        who: String,
    },
    GuestVideoLimit {
        who: String,
        width: u32,
        height: u32,
        fps: u32,
    },
    NoCommonCodec,
    VideoFormatReduced,
    EncoderFailed {
        codec: String,
    },
    CaptureStalled {
        secs: u64,
    },
    ServerNotice,
    HandoffReplyFailed,
    Internal,
}

fn who(name: &str) -> &str {
    if name.is_empty() { "a guest" } else { name }
}

impl fmt::Display for SessionWarning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SessionWarning::NoVoice => f.write_str("no voice"),
            SessionWarning::NoVoiceProcessing => f.write_str("no voice processing"),
            SessionWarning::NoGameAudio => f.write_str("no game audio"),
            SessionWarning::GameAudioMixed => {
                f.write_str("this audio source cannot split by application: sending everything")
            }
            SessionWarning::GameAudioStopped => f.write_str("the game audio stopped"),
            SessionWarning::AudioFailed => f.write_str("audio problem"),
            SessionWarning::InputDenied => f.write_str("the system input permission was denied"),
            SessionWarning::InputFailed => f.write_str("input problem"),
            SessionWarning::PadNotCreated { who: name, slot } => write!(
                f,
                "could not create the controller of {} (player {slot})",
                who(name)
            ),
            SessionWarning::GuestInputDisabled { who: name } => {
                write!(f, "the input of {} cannot be accepted", who(name))
            }
            SessionWarning::HostKeyUnverified => f.write_str(
                "the host's input key does not verify: input stays disabled in this room",
            ),
            SessionWarning::InputKeyFailed => f.write_str("could not derive the input key"),
            SessionWarning::Encryption => f.write_str("room encryption problem"),
            SessionWarning::ChatSendFailed => f.write_str("could not send the chat message"),
            SessionWarning::ChatClearFailed => f.write_str("could not clear the chat"),
            SessionWarning::SameIdentity { who: name } => write!(
                f,
                "{} uses the same identity as the host; rejected",
                who(name)
            ),
            SessionWarning::GuestJoinFailed { who: name } => {
                write!(f, "{} could not join", who(name))
            }
            SessionWarning::GuestUnreachable { who: name, relay } => {
                let how = if *relay {
                    "either directly or through the relay"
                } else {
                    "directly and the room has no relay"
                };
                write!(f, "{} cannot connect {how}", who(name))
            }
            SessionWarning::GuestConnectFailed { who: name } => {
                write!(f, "{} could not finish connecting", who(name))
            }
            SessionWarning::GuestVideoLimit {
                who: name,
                width,
                height,
                fps,
            } => write!(
                f,
                "{} supports up to {width}×{height} at {fps} fps",
                who(name)
            ),
            SessionWarning::NoCommonCodec => {
                f.write_str("there is no codec that the host encodes and every guest decodes")
            }
            SessionWarning::VideoFormatReduced => {
                f.write_str("the video goes in a simpler color format than chosen")
            }
            SessionWarning::EncoderFailed { codec } => {
                write!(f, "could not open the {codec} encoder")
            }
            SessionWarning::CaptureStalled { secs } => {
                write!(f, "the capture has not produced new images for {secs} s")
            }
            SessionWarning::ServerNotice => f.write_str("the server reported a problem"),
            SessionWarning::HandoffReplyFailed => f.write_str("could not reply to the host"),
            SessionWarning::Internal => f.write_str("internal problem"),
        }
    }
}
