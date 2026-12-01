use super::trouble::{shown, trouble_kind};
use super::*;

pub(super) fn activity(activity: Activity) -> &'static str {
    match activity {
        Activity::Idle => "idle",
        Activity::Hosting => "hosting",
        Activity::Playing => "playing",
    }
}

pub(super) fn from_signal(message: SignalMessage) -> Option<UiEvent> {
    Some(match message {
        SignalMessage::Invited {
            from_user,
            from_name,
            code,
        } => UiEvent::Invited {
            from_user,
            from_name,
            code,
        },
        SignalMessage::Presence { user, online } => UiEvent::Presence { user, online },
        SignalMessage::Activity { user, activity: a } => UiEvent::Activity {
            user,
            activity: activity(a),
        },
        SignalMessage::OwnRooms { rooms } => UiEvent::OwnRooms { rooms },
        SignalMessage::Avatar { user, avatar } => UiEvent::Avatar { user, avatar },
        SignalMessage::JoinRequested {
            from_user,
            from_name,
        } => UiEvent::JoinRequested {
            from_user,
            from_name,
        },
        SignalMessage::JoinDeclined {
            from_user,
            from_name,
        } => UiEvent::JoinDeclined {
            from_user,
            from_name,
        },
        SignalMessage::FriendRequested {
            from_user,
            from_name,
        } => UiEvent::FriendRequested {
            from_user,
            from_name,
        },
        SignalMessage::Error { message, .. } => UiEvent::JoinRequestFailed {
            message: Some(message),
        },
        _ => return None,
    })
}

pub fn from_lobby(event: LobbyEvent) -> Option<UiEvent> {
    match event {
        LobbyEvent::Online { rtt_ms } => Some(UiEvent::ServerStatus {
            online: true,
            rtt_ms: Some(rtt_ms),
        }),
        LobbyEvent::Offline(_) => Some(UiEvent::ServerStatus {
            online: false,
            rtt_ms: None,
        }),
        LobbyEvent::SendFailed(message) => Some(UiEvent::JoinRequestFailed { message }),
        LobbyEvent::Signal(message) => from_signal(message),
        LobbyEvent::ProtocolRejected => None,
    }
}

pub(super) fn quality(level: QualityLevel) -> &'static str {
    match level {
        QualityLevel::Excellent => "excellent",
        QualityLevel::Good => "good",
        QualityLevel::Acceptable => "acceptable",
        QualityLevel::Poor => "poor",
    }
}

pub fn from_session(event: &SessionEvent) -> Option<UiEvent> {
    Some(match event {
        SessionEvent::Joined {
            host_name,
            safety_number,
            ..
        } => UiEvent::Joined {
            host_name: host_name.clone(),
            safety_number: safety_number.to_string(),
        },
        SessionEvent::Connected { path, .. } => UiEvent::Connected {
            relayed: *path == Path::Relayed,
        },
        SessionEvent::QualityEstimate { rtt_ms, level } => UiEvent::Quality {
            rtt_ms: *rtt_ms,
            level: quality(*level),
        },
        SessionEvent::Reconnecting {
            attempt,
            of,
            retry_in,
            reason,
        } => UiEvent::Reconnecting {
            attempt: *attempt,
            of: *of,
            retry_in_ms: u64::try_from(retry_in.as_millis()).unwrap_or(u64::MAX),
            reason: reason.clone(),
        },
        SessionEvent::Reconnected { path } => UiEvent::Reconnected {
            relayed: *path == Path::Relayed,
        },
        SessionEvent::Trouble { trouble, active } => UiEvent::Trouble {
            kind: trouble_kind(trouble)?,
            active: shown(trouble, *active),
        },
        SessionEvent::VideoCodec { codec, detail } => UiEvent::VideoCodec {
            codec: codec.to_string(),
            detail: detail.clone(),
        },
        SessionEvent::Members(members) => UiEvent::Members {
            members: members
                .iter()
                .map(|member| Member {
                    guest: member.guest,
                    user: member.user,
                    name: member.name.clone(),
                    avatar: member.avatar,
                    you: member.you,
                })
                .collect(),
        },
        SessionEvent::ChatMessage(line) => UiEvent::Chat(line.into()),
        SessionEvent::ChatHistory { messages } => UiEvent::ChatHistory {
            messages: messages.iter().map(Chat::from).collect(),
        },
        SessionEvent::ChatCleared => UiEvent::ChatCleared,
        SessionEvent::ChatRejected { reason } => UiEvent::ChatRejected {
            reason: reason.clone(),
        },
        SessionEvent::MoveToRoom { code, host_name } => UiEvent::MoveToRoom {
            code: code.clone(),
            host_name: host_name.clone(),
        },
        SessionEvent::RelayUnavailable(problem) => UiEvent::Warning {
            sentence: sentence::relay(problem),
        },
        SessionEvent::Warning(warning) => UiEvent::Warning {
            sentence: sentence::warning(warning),
        },
        SessionEvent::Audio(issue) => UiEvent::Warning {
            sentence: sentence::audio(issue),
        },
        SessionEvent::Invited {
            from_user,
            from_name,
            code,
        } => UiEvent::Invited {
            from_user: *from_user,
            from_name: from_name.clone(),
            code: code.clone(),
        },
        SessionEvent::Presence { user, online } => UiEvent::Presence {
            user: *user,
            online: *online,
        },
        SessionEvent::Activity { user, activity: a } => UiEvent::Activity {
            user: *user,
            activity: activity(*a),
        },
        SessionEvent::OwnRooms(rooms) => UiEvent::OwnRooms {
            rooms: rooms.clone(),
        },
        SessionEvent::Avatar { user, avatar } => UiEvent::Avatar {
            user: *user,
            avatar: *avatar,
        },
        SessionEvent::JoinDeclined {
            from_user,
            from_name,
        } => UiEvent::JoinDeclined {
            from_user: *from_user,
            from_name: from_name.clone(),
        },
        SessionEvent::FriendRequested {
            from_user,
            from_name,
        } => UiEvent::FriendRequested {
            from_user: *from_user,
            from_name: from_name.clone(),
        },
        SessionEvent::Ended(error) => UiEvent::Ended {
            error: error.as_ref().map(sentence::session),
        },
        _ => return None,
    })
}
