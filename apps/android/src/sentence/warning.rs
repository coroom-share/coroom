use coroom_session::remote::SessionWarning;

use super::{Arg, Sentence};

fn who(name: &str) -> Arg {
    if name.is_empty() {
        Sentence::new("warning_a_guest").into()
    } else {
        name.into()
    }
}

pub fn warning(warning: &SessionWarning) -> Sentence {
    match warning {
        SessionWarning::NoVoice => Sentence::logged("warning_no_voice"),
        SessionWarning::NoVoiceProcessing => Sentence::logged("warning_no_voice_processing"),
        SessionWarning::NoGameAudio => Sentence::logged("warning_no_game_audio"),
        SessionWarning::GameAudioMixed => Sentence::new("warning_game_audio_mixed"),
        SessionWarning::GameAudioStopped => Sentence::logged("warning_game_audio_stopped"),
        SessionWarning::AudioFailed => Sentence::logged("warning_audio_failed"),
        SessionWarning::InputDenied => Sentence::new("warning_input_denied"),
        SessionWarning::InputFailed => Sentence::logged("warning_input_failed"),
        SessionWarning::PadNotCreated { who: name, slot } => {
            Sentence::new("warning_pad_not_created")
                .with(who(name))
                .with(u64::from(*slot))
        }
        SessionWarning::GuestInputDisabled { who: name } => {
            Sentence::new("warning_guest_input_disabled").with(who(name))
        }
        SessionWarning::HostKeyUnverified => Sentence::new("warning_host_key_unverified"),
        SessionWarning::InputKeyFailed => Sentence::logged("warning_input_key_failed"),
        SessionWarning::Encryption => Sentence::logged("warning_encryption"),
        SessionWarning::ChatSendFailed => Sentence::logged("warning_chat_send_failed"),
        SessionWarning::ChatClearFailed => Sentence::logged("warning_chat_clear_failed"),
        SessionWarning::SameIdentity { who: name } => {
            Sentence::new("warning_same_identity").with(who(name))
        }
        SessionWarning::GuestJoinFailed { who: name } => Sentence::new("warning_guest_join_failed")
            .with(who(name))
            .with(super::log_place()),
        SessionWarning::GuestUnreachable { who: name, relay } => {
            let id = if *relay {
                "warning_guest_unreachable_relay"
            } else {
                "warning_guest_unreachable"
            };
            Sentence::new(id).with(who(name))
        }
        SessionWarning::GuestConnectFailed { who: name } => {
            Sentence::new("warning_guest_connect_failed")
                .with(who(name))
                .with(super::log_place())
        }
        SessionWarning::GuestVideoLimit {
            who: name,
            width,
            height,
            fps,
        } => Sentence::new("warning_guest_video_limit")
            .with(who(name))
            .with(u64::from(*width))
            .with(u64::from(*height))
            .with(u64::from(*fps)),
        SessionWarning::NoCommonCodec => Sentence::new("warning_no_common_codec"),
        SessionWarning::VideoFormatReduced => Sentence::new("warning_video_format_reduced"),
        SessionWarning::EncoderFailed { codec } => Sentence::new("warning_encoder_failed")
            .with(codec.as_str())
            .with(super::log_place()),
        SessionWarning::CaptureStalled { secs } => {
            Sentence::new("warning_capture_stalled").with(*secs)
        }
        SessionWarning::ServerNotice => Sentence::logged("warning_server_notice"),
        SessionWarning::HandoffReplyFailed => Sentence::logged("warning_handoff_reply_failed"),
        SessionWarning::Internal => Sentence::logged("warning_internal"),
    }
}
