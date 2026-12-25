use coroom_transport::proto::control::ControlMessage;
use coroom_transport::proto::signal::SignalMessage;

use super::room::Room;
use super::send;
use crate::SessionError;
use crate::remote::{Command, SessionEvent, lock};

impl Room {
    pub(super) async fn on_command(
        &mut self,
        command: Option<Command>,
    ) -> Option<Result<(), SessionError>> {
        let ctx = &self.ctx;
        match command {
            Some(Command::Kick(guest)) => return self.remove(guest, true).await.err().map(Err),
            Some(Command::PermissionsChanged(guest)) => ctx.send_permissions(guest),
            Some(Command::GamepadMode { guest, slot, raw }) => {
                ctx.send_to_guest(guest, &ControlMessage::GamepadMode { slot, raw });
            }
            Some(Command::GamepadStatus {
                guest,
                slot,
                state,
                note,
            }) => {
                ctx.send_to_guest(guest, &ControlMessage::GamepadStatus { slot, state, note });
            }
            Some(Command::GamepadOutput { guest, slot, data }) => {
                ctx.send_to_guest(guest, &ControlMessage::GamepadOutput { slot, data });
            }
            Some(Command::GamepadRumble {
                guest,
                slot,
                rumble,
            }) => {
                let message = ControlMessage::GamepadRumble {
                    slot,
                    strong: rumble.strong,
                    weak: rumble.weak,
                };
                ctx.send_to_guest(guest, &message);
            }
            Some(Command::Video(change)) => ctx.change_video(change),
            Some(Command::Chat(text)) => ctx.chat_from_host(text),
            Some(Command::ChatImage {
                text,
                image,
                sealed,
            }) => ctx.chat_image_from_host(text, image, sealed),
            Some(Command::ChatClear) => ctx.chat_clear(),
            Some(Command::OfferHandoff(guest)) => {
                let can_host = lock(&ctx.core.guests)
                    .get(&guest)
                    .is_some_and(|status| status.can_host);
                if can_host {
                    ctx.send_to_guest(guest, &ControlMessage::HandoffOffer);
                } else {
                    ctx.core
                        .emit(SessionEvent::HandoffReply { guest, code: None });
                }
            }
            Some(Command::CancelHandoff(guest)) => {
                ctx.send_to_guest(guest, &ControlMessage::HandoffCancel);
            }
            Some(Command::MoveToRoom {
                code,
                host_name,
                done,
            }) => self.move_all(ControlMessage::MoveToRoom { code, host_name }, done),
            Some(Command::Reconnect) => {}
            Some(Command::Invite(user)) => {
                let invite = SignalMessage::Invite {
                    to_user: user,
                    code: self.code.clone(),
                };
                return send(&ctx.signal, invite).await.err().map(Err);
            }
            Some(Command::DeclineJoin(user)) => {
                let decline = SignalMessage::JoinDecline { to_user: user };
                return send(&ctx.signal, decline).await.err().map(Err);
            }
            Some(Command::Close) | None => return Some(Ok(())),
        }
        None
    }
}
