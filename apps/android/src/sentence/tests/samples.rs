use super::*;

fn text() -> String {
    "detail".to_owned()
}

pub fn accounts() -> Vec<AccountError> {
    vec![
        AccountError::Unreachable(text()),
        AccountError::Certificate(text()),
        AccountError::InvalidAddress(text()),
        AccountError::Credentials,
        AccountError::TooManyAttempts,
        AccountError::NameTaken,
        AccountError::Invitation,
        AccountError::Server(text()),
        AccountError::Local(text()),
    ]
}

fn audio_errors() -> Vec<AudioError> {
    vec![
        AudioError::DeviceLost,
        AudioError::NoSuchDevice(text()),
        AudioError::Stopped,
        AudioError::Unsupported(text()),
        AudioError::Codec(text()),
        AudioError::Backend(text()),
        AudioError::BufferTooSmall {
            needed: 2,
            available: 1,
        },
    ]
}

fn chats() -> Vec<ChatError> {
    vec![
        ChatError::Empty,
        ChatError::TooLong { chars: 2001 },
        ChatError::ControlCharacters,
        ChatError::TooFast { wait_secs: 3 },
        ChatError::Opening,
        ChatError::NoHost,
        ChatError::NoKeys,
        ChatError::Ended,
        ChatError::Failed(text()),
        ChatError::ImageTooLarge { bytes: 3 << 20 },
        ChatError::ImageInvalid,
        ChatError::TooManyImages { wait_secs: 41 },
    ]
}

fn warnings() -> Vec<SessionWarning> {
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

pub fn every() -> Vec<Sentence> {
    let mut all: Vec<Sentence> = accounts().iter().map(account).collect();
    all.extend(
        [
            FriendError::NoSuchUser,
            FriendError::NoSuchRequest,
            FriendError::NotFriends,
        ]
        .iter()
        .map(friend),
    );
    all.extend(
        [
            FriendChange::Befriended(text()),
            FriendChange::Requested(text()),
            FriendChange::Withdrawn,
            FriendChange::Removed,
        ]
        .iter()
        .map(friend_change),
    );
    all.extend(
        [
            SessionError::Rejected(text()),
            SessionError::Media(text()),
            SessionError::Crypto(text()),
            SessionError::Join(JoinFailure::NoRoom),
            SessionError::Join(JoinFailure::Full),
            SessionError::Join(JoinFailure::ServerSilent),
            SessionError::Join(JoinFailure::IdentityChanged),
        ]
        .iter()
        .map(session),
    );
    all.extend(chats().iter().map(chat));
    for err in audio_errors() {
        all.push(audio(&AudioIssue::MicUnavailable(err.clone())));
        all.push(audio(&AudioIssue::MicLost(err.clone())));
        all.push(audio(&AudioIssue::SpeakerUnavailable(err.clone())));
        all.push(audio(&AudioIssue::SpeakerLost(err)));
    }
    all.extend(
        [
            RelayProblem::Disabled,
            RelayProblem::QuotaExceeded(text()),
            RelayProblem::Unusable(text()),
            RelayProblem::Stopped(text()),
        ]
        .iter()
        .map(relay),
    );
    all.extend(warnings().iter().map(warning));
    all.extend(
        [
            UpdateError::Network(text()),
            UpdateError::Damaged(text()),
            UpdateError::Disk(text()),
            UpdateError::Install(text()),
        ]
        .iter()
        .map(update_text),
    );
    all.extend(
        [
            PadNote::NoRawInterface,
            PadNote::NoPermission,
            PadNote::HeldElsewhere,
            PadNote::NotThisSystem,
            PadNote::RawBroke,
            PadNote::NotAGamepad,
            PadNote::NeedsKeyboardMouse,
            PadNote::HostCouldNotCreate,
            PadNote::PassthroughStopped,
        ]
        .into_iter()
        .filter_map(pad_note),
    );
    all.push(session(&SessionError::Removed));
    all.extend(
        [
            "error_no_decoder",
            "readiness_controller_unreadable",
            "update_close_room",
            "error_update_network",
        ]
        .map(Sentence::new),
    );
    all
}
