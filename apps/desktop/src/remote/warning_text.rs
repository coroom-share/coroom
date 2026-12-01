use coroom_session::remote::SessionWarning;

fn who(name: &str) -> String {
    if name.is_empty() {
        t!("warning-a-guest").to_owned()
    } else {
        name.to_owned()
    }
}

pub fn warning_text(warning: &SessionWarning) -> String {
    let path = || crate::logging::log_path().display().to_string();
    match warning {
        SessionWarning::NoVoice => t!("warning-no-voice", path = path()),
        SessionWarning::NoVoiceProcessing => t!("warning-no-voice-processing", path = path()),
        SessionWarning::NoGameAudio => t!("warning-no-game-audio", path = path()),
        SessionWarning::GameAudioMixed => t!("warning-game-audio-mixed").to_owned(),
        SessionWarning::GameAudioStopped => t!("warning-game-audio-stopped", path = path()),
        SessionWarning::AudioFailed => t!("warning-audio-failed", path = path()),
        SessionWarning::InputDenied => t!("warning-input-denied").to_owned(),
        SessionWarning::InputFailed => t!("warning-input-failed", path = path()),
        SessionWarning::PadNotCreated { who: name, slot } => {
            t!("warning-pad-not-created", who = who(name), slot = slot)
        }
        SessionWarning::GuestInputDisabled { who: name } => {
            t!("warning-guest-input-disabled", who = who(name))
        }
        SessionWarning::HostKeyUnverified => t!("warning-host-key-unverified").to_owned(),
        SessionWarning::InputKeyFailed => t!("warning-input-key-failed", path = path()),
        SessionWarning::Encryption => t!("warning-encryption", path = path()),
        SessionWarning::ChatSendFailed => t!("warning-chat-send-failed", path = path()),
        SessionWarning::ChatClearFailed => t!("warning-chat-clear-failed", path = path()),
        SessionWarning::SameIdentity { who: name } => t!("warning-same-identity", who = who(name)),
        SessionWarning::GuestJoinFailed { who: name } => {
            t!("warning-guest-join-failed", who = who(name), path = path())
        }
        SessionWarning::GuestUnreachable { who: name, relay } => {
            if *relay {
                t!("warning-guest-unreachable-relay", who = who(name))
            } else {
                t!("warning-guest-unreachable", who = who(name))
            }
        }
        SessionWarning::GuestConnectFailed { who: name } => {
            t!(
                "warning-guest-connect-failed",
                who = who(name),
                path = path()
            )
        }
        SessionWarning::GuestVideoLimit {
            who: name,
            width,
            height,
            fps,
        } => t!(
            "warning-guest-video-limit",
            who = who(name),
            width = width,
            height = height,
            fps = fps
        ),
        SessionWarning::NoCommonCodec => t!("warning-no-common-codec").to_owned(),
        SessionWarning::VideoFormatReduced => t!("warning-video-format-reduced").to_owned(),
        SessionWarning::EncoderFailed { codec } => {
            t!("warning-encoder-failed", codec = codec, path = path())
        }
        SessionWarning::CaptureStalled { secs } => t!("warning-capture-stalled", secs = secs),
        SessionWarning::ServerNotice => t!("warning-server-notice", path = path()),
        SessionWarning::HandoffReplyFailed => t!("warning-handoff-reply-failed", path = path()),
        SessionWarning::Internal => t!("warning-internal", path = path()),
    }
}
