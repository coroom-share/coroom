use super::*;

pub fn every() -> Vec<SessionWarning> {
    let who = || "Bea".to_owned();
    vec![
        SessionWarning::NoVoice,
        SessionWarning::NoVoiceProcessing,
        SessionWarning::NoGameAudio,
        SessionWarning::GameAudioMixed,
        SessionWarning::GameAudioStopped,
        SessionWarning::AudioFailed,
        SessionWarning::InputDenied,
        SessionWarning::InputFailed,
        SessionWarning::PadNotCreated {
            who: who(),
            slot: 2,
        },
        SessionWarning::GuestInputDisabled { who: String::new() },
        SessionWarning::HostKeyUnverified,
        SessionWarning::InputKeyFailed,
        SessionWarning::Encryption,
        SessionWarning::ChatSendFailed,
        SessionWarning::ChatClearFailed,
        SessionWarning::SameIdentity { who: who() },
        SessionWarning::GuestJoinFailed { who: who() },
        SessionWarning::GuestUnreachable {
            who: who(),
            relay: false,
        },
        SessionWarning::GuestUnreachable {
            who: who(),
            relay: true,
        },
        SessionWarning::GuestConnectFailed { who: who() },
        SessionWarning::GuestVideoLimit {
            who: who(),
            width: 1280,
            height: 720,
            fps: 30,
        },
        SessionWarning::NoCommonCodec,
        SessionWarning::VideoFormatReduced,
        SessionWarning::EncoderFailed {
            codec: "AV1".to_owned(),
        },
        SessionWarning::CaptureStalled { secs: 5 },
        SessionWarning::ServerNotice,
        SessionWarning::HandoffReplyFailed,
        SessionWarning::Internal,
    ]
}
