use coroom_session::remote::SessionWarning;

fn who(name: &str) -> String {
    if name.is_empty() {
        t!("warning-a-guest").to_owned()
    } else {
        name.to_owned()
    }
}

pub fn warning_text(warning: &SessionWarning) -> String {
    match warning {
        SessionWarning::NoVoice => t!("warning-no-voice").to_owned(),
        SessionWarning::NoVoiceProcessing => t!("warning-no-voice-processing").to_owned(),
        SessionWarning::NoGameAudio => t!("warning-no-game-audio").to_owned(),
        SessionWarning::GameAudioMixed => t!("warning-game-audio-mixed").to_owned(),
        SessionWarning::GameAudioStopped => t!("warning-game-audio-stopped").to_owned(),
        SessionWarning::AudioFailed => t!("warning-audio-failed").to_owned(),
        SessionWarning::InputDenied => t!("warning-input-denied").to_owned(),
        SessionWarning::InputFailed => t!("warning-input-failed").to_owned(),
        SessionWarning::PadNotCreated { who: name, .. } => {
            t!("warning-pad-not-created", who = who(name))
        }
        SessionWarning::GuestInputDisabled { who: name } => {
            t!("warning-guest-input-disabled", who = who(name))
        }
        SessionWarning::HostKeyUnverified => t!("warning-host-key-unverified").to_owned(),
        SessionWarning::InputKeyFailed => t!("warning-input-key-failed").to_owned(),
        SessionWarning::Encryption => t!("warning-encryption").to_owned(),
        SessionWarning::ChatSendFailed => t!("warning-chat-send-failed").to_owned(),
        SessionWarning::ChatClearFailed => t!("warning-chat-clear-failed").to_owned(),
        SessionWarning::SameIdentity { who: name } => t!("warning-same-identity", who = who(name)),
        SessionWarning::GuestJoinFailed { who: name } => {
            t!("warning-guest-join-failed", who = who(name))
        }
        SessionWarning::GuestUnreachable { who: name, relay } => {
            if *relay {
                t!("warning-guest-unreachable-relay", who = who(name))
            } else {
                t!("warning-guest-unreachable", who = who(name))
            }
        }
        SessionWarning::GuestConnectFailed { who: name } => {
            t!("warning-guest-connect-failed", who = who(name))
        }
        SessionWarning::GuestVideoLimit { who: name, .. } => {
            t!("warning-guest-video-limit", who = who(name))
        }
        SessionWarning::NoCommonCodec => t!("warning-no-common-codec").to_owned(),
        SessionWarning::VideoFormatReduced => t!("warning-video-format-reduced").to_owned(),
        SessionWarning::EncoderFailed { .. } => t!("warning-encoder-failed").to_owned(),
        SessionWarning::CaptureStalled { .. } => t!("warning-capture-stalled").to_owned(),
        SessionWarning::ServerNotice => t!("warning-server-notice").to_owned(),
        SessionWarning::HandoffReplyFailed => t!("warning-handoff-reply-failed").to_owned(),
        SessionWarning::Internal => t!("warning-internal").to_owned(),
    }
}
