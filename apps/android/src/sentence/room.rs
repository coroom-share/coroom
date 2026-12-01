use coroom_session::audio::AudioError;
use coroom_session::input::gamepad::PadNote;
use coroom_session::remote::audio::AudioIssue;
use coroom_session::remote::{ChatError, RelayProblem};
use coroom_session::transport::proto::control::CHAT_TEXT_MAX_CHARS;
use coroom_session::{ErrorKind, SessionError};

use super::{Failure, Sentence};

pub fn session(err: &SessionError) -> Sentence {
    match (err.kind(), err) {
        (ErrorKind::Network, _) => Sentence::new("error_server_unreachable"),
        (ErrorKind::Rejected, _) => Sentence::new("error_server_rejected"),
        (ErrorKind::Media, _) => Sentence::logged("error_media"),
        (ErrorKind::Encryption, _) => Sentence::logged("error_encryption"),
        (ErrorKind::Chat, SessionError::Chat(err)) => chat(err),
        _ => Sentence::logged("error_unknown"),
    }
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
        ChatError::Failed(_) => Sentence::logged("chat_error_failed"),
    }
}

fn audio_error(err: &AudioError) -> Sentence {
    match err {
        AudioError::DeviceLost => Sentence::new("audio_error_disconnected"),
        AudioError::NoSuchDevice(name) => {
            Sentence::new("audio_error_not_exists").with(name.as_str())
        }
        AudioError::Stopped => Sentence::new("audio_error_stopped"),
        AudioError::Unsupported(_) => Sentence::logged("audio_error_not_available"),
        AudioError::Codec(_) => Sentence::logged("audio_error_codec"),
        AudioError::Backend(_) => Sentence::logged("audio_error_system"),
        AudioError::BufferTooSmall { .. } => Sentence::new("audio_error_internal"),
    }
}

pub fn audio(issue: &AudioIssue) -> Sentence {
    let (id, err) = match issue {
        AudioIssue::MicUnavailable(err) => ("audio_microphone_not_opened", err),
        AudioIssue::MicLost(err) => ("audio_microphone_stopped", err),
        AudioIssue::SpeakerUnavailable(err) => ("audio_output_not_opened", err),
        AudioIssue::SpeakerLost(err) => ("audio_output_stopped", err),
    };
    Sentence::new(id).with(audio_error(err))
}

pub fn relay(problem: &RelayProblem) -> Sentence {
    let reason = match problem {
        RelayProblem::Disabled => Sentence::new("error_relay_disabled"),
        RelayProblem::QuotaExceeded(_) => Sentence::new("error_relay_quota"),
        RelayProblem::Unusable(_) => Sentence::logged("error_relay_unusable"),
        RelayProblem::Stopped(_) => Sentence::logged("error_relay_stopped"),
    };
    Sentence::new("room_without_relay").with(reason)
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
