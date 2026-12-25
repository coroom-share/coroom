mod link;

use std::fmt;

use super::SessionEvent;
use crate::remote::permissions_label;

impl fmt::Display for SessionEvent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SessionEvent::RoomCreated { code, fingerprint } => write!(
                f,
                "Room created. Code: {code}\n  Host fingerprint: {fingerprint}"
            ),
            SessionEvent::GuestJoined {
                guest,
                name,
                fingerprint,
                safety_number,
                permissions,
                ..
            } => write!(
                f,
                "Guest {} ({name}) in the room ({}).\n  Fingerprint: {fingerprint}\n  Safety \
                 number: {safety_number}",
                guest.0,
                permissions_label(permissions)
            ),
            SessionEvent::GuestConnected {
                guest,
                path,
                remote,
            } => write!(f, "Guest {} connected ({path}, {remote}).", guest.0),
            SessionEvent::GuestLeft {
                guest,
                kicked: true,
            } => write!(f, "Guest {} kicked; room keys rotated.", guest.0),
            SessionEvent::GuestLeft { guest, .. } => write!(f, "Guest {} left the room.", guest.0),
            SessionEvent::Joined {
                host_name,
                host_fingerprint,
                safety_number,
            } => write!(
                f,
                "Inside {host_name}'s room.\n  Host fingerprint: {host_fingerprint}\n  Safety \
                 number: {safety_number} (compare it with the one the host sees)"
            ),
            SessionEvent::Members(members) => {
                let names: Vec<&str> = members.iter().map(|m| m.name.as_str()).collect();
                write!(f, "In the room: {}.", names.join(", "))
            }
            SessionEvent::HandoffOffered => f.write_str("The host offers to hand you the room."),
            SessionEvent::HandoffCancelled => {
                f.write_str("The host no longer offers to hand you the room.")
            }
            SessionEvent::HandoffReply {
                guest,
                code: Some(code),
            } => write!(f, "Guest {} opened room {code}.", guest.0),
            SessionEvent::HandoffReply { guest, code: None } => {
                write!(f, "Guest {} declines the room.", guest.0)
            }
            SessionEvent::MoveToRoom { code, host_name } => {
                write!(f, "The room moves to {host_name}: code {code}.")
            }
            SessionEvent::SourceLost => f.write_str(
                "What you were sharing closed: the room continues with voice and chat only.",
            ),
            SessionEvent::Sharing(true) => f.write_str("The host is sharing their screen."),
            SessionEvent::Sharing(false) => {
                f.write_str("Nobody is sharing: the room is voice and chat only.")
            }
            SessionEvent::VideoStalled(true) => {
                f.write_str("The video stopped arriving: recovering it.")
            }
            SessionEvent::VideoStalled(false) => f.write_str("The video is back."),
            SessionEvent::Trouble { trouble, active } => {
                let state = if *active { "now" } else { "over" };
                write!(f, "Trouble {state}: {trouble}")
            }
            SessionEvent::Invited {
                from_name, code, ..
            } => write!(f, "{from_name} invites you to their room {code}."),
            SessionEvent::JoinRequested { from_name, .. } => {
                write!(f, "{from_name} asks to join the room.")
            }
            SessionEvent::JoinDeclined { from_name, .. } => {
                write!(f, "{from_name} won't let you in right now.")
            }
            SessionEvent::FriendRequested { from_name, .. } => {
                write!(f, "{from_name} sent you a friend request.")
            }
            SessionEvent::Activity { user, activity } => {
                write!(f, "User {user} is {activity:?}.")
            }
            SessionEvent::OwnRooms(rooms) => {
                write!(f, "Own rooms on other devices: {}.", rooms.len())
            }
            SessionEvent::Presence { user, online: true } => write!(f, "User {user} connected."),
            SessionEvent::Presence {
                user,
                online: false,
            } => write!(f, "User {user} disconnected."),
            SessionEvent::Avatar { user, .. } => write!(f, "User {user} changed their avatar."),
            SessionEvent::ChatMessage(line) => write!(f, "{line}"),
            SessionEvent::ChatHistory { messages } if messages.is_empty() => {
                f.write_str("Chat history: empty.")
            }
            SessionEvent::ChatHistory { messages } => {
                write!(f, "Chat history ({} messages):", messages.len())?;
                for line in messages {
                    write!(f, "\n  {line}")?;
                }
                Ok(())
            }
            SessionEvent::ChatCleared => f.write_str("The host cleared the chat."),
            SessionEvent::ChatImage { id, state } => write!(f, "Chat image {id}: {state}."),
            SessionEvent::ChatRejected { reason } => {
                write!(f, "Chat message discarded: {reason}.")
            }
            SessionEvent::Ended(None) => f.write_str("Session ended."),
            SessionEvent::Ended(Some(err)) => write!(f, "Session ended: {err}."),
            other => other.fmt_link(f),
        }
    }
}
