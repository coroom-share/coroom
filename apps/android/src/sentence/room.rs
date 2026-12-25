use coroom_session::input::gamepad::PadNote;
use coroom_session::remote::audio::AudioIssue;
use coroom_session::remote::{ChatError, JoinFailure, RelayProblem};
use coroom_session::transport::proto::control::CHAT_TEXT_MAX_CHARS;
use coroom_session::{ErrorKind, SessionError};

use super::{Failure, Sentence};

pub fn session(err: &SessionError) -> Sentence {
    if let SessionError::Join(failure) = err {
        return join(failure);
    }
    match (err.kind(), err) {
        (ErrorKind::Network, _) => Sentence::new("error_server_unreachable"),
        (ErrorKind::Rejected, _) => Sentence::new("error_server_rejected"),
        (ErrorKind::Media, _) => Sentence::new("error_media"),
        (ErrorKind::Encryption, _) => Sentence::new("error_encryption"),
        (ErrorKind::Chat, SessionError::Chat(err)) => chat(err),
        _ => Sentence::new("error_unknown"),
    }
}

fn join(failure: &JoinFailure) -> Sentence {
    Sentence::new(match failure {
        JoinFailure::NoRoom => "join_no_room",
        JoinFailure::Full => "join_full",
        JoinFailure::ServerSilent => "error_server_unreachable",
        JoinFailure::IdentityChanged => "join_identity_changed",
    })
}

pub fn chat(err: &ChatError) -> Sentence {
    match err {
        ChatError::Empty => Sentence::new("chat_error_empty"),
        ChatError::TooLong { chars } => Sentence::new("chat_error_too_long")
            .with(CHAT_TEXT_MAX_CHARS as u64)
            .with(*chars as u64),
        ChatError::ControlCharacters => Sentence::new("chat_error_control"),
        ChatError::TooFast { wait_secs } => Sentence::new("chat_error_too_fast").with(*wait_secs),
        ChatError::Opening => Sentence::new("chat_error_opening"),
        ChatError::NoHost => Sentence::new("chat_error_no_host"),
        ChatError::NoKeys => Sentence::new("chat_still_not_available"),
        ChatError::Ended => Sentence::new("chat_error_ended"),
        ChatError::Failed(_) => Sentence::new("chat_error_failed"),
        ChatError::ImageTooLarge { .. } => Sentence::new("chat_error_image_too_large"),
        ChatError::ImageInvalid => Sentence::new("chat_error_image_invalid"),
        ChatError::TooManyImages { wait_secs } => {
            Sentence::new("chat_error_too_many_images").with(*wait_secs)
        }
    }
}

pub fn audio(issue: &AudioIssue) -> Sentence {
    Sentence::new(match issue {
        AudioIssue::MicUnavailable(_) => "audio_microphone_not_opened",
        AudioIssue::MicLost(_) => "audio_microphone_stopped",
        AudioIssue::SpeakerUnavailable(_) => "audio_output_not_opened",
        AudioIssue::SpeakerLost(_) => "audio_output_stopped",
    })
}

pub fn relay(problem: &RelayProblem) -> Sentence {
    Sentence::new(match problem {
        RelayProblem::Disabled => "error_relay_disabled",
        RelayProblem::QuotaExceeded(_) => "error_relay_quota",
        RelayProblem::Unusable(_) => "error_relay_unusable",
        RelayProblem::Stopped(_) => "error_relay_stopped",
    })
}

pub fn pad_note(note: PadNote) -> Option<Sentence> {
    let id = match note {
        PadNote::NoRawInterface => "pad_note_no_raw_interface",
        PadNote::NoPermission => "pad_note_no_permission",
        PadNote::HeldElsewhere => "pad_note_held_elsewhere",
        PadNote::NotThisSystem => "pad_note_not_this_system",
        PadNote::RawBroke => "pad_note_raw_broke",
        PadNote::NotAGamepad => "pad_note_not_a_gamepad",
        PadNote::NeedsKeyboardMouse => "pad_note_needs_keyboard_mouse",
        PadNote::HostCouldNotCreate => "pad_note_host_could_not_create",
        PadNote::PassthroughStopped => "pad_note_passthrough_stopped",
        PadNote::Unknown => return None,
    };
    Some(Sentence::new(id))
}

impl From<SessionError> for Failure {
    fn from(err: SessionError) -> Self {
        Failure::new(session(&err), err.to_string())
    }
}

impl From<ChatError> for Failure {
    fn from(err: ChatError) -> Self {
        Failure::new(chat(&err), err.to_string())
    }
}
