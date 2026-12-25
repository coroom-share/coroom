use coroom_transport::proto::control::ControlMessage;
use coroom_transport::proto::signal::SignalMessage;

use super::room::Room;
use super::{crypto, send};
use crate::remote::wire::Payload;
use crate::remote::{SessionEvent, lock};
use crate::{GuestId, SessionError};

impl Room {
    pub(super) async fn remove(
        &mut self,
        guest: GuestId,
        kicked: bool,
    ) -> Result<(), SessionError> {
        let Some(member) = self.members.remove(&guest) else {
            return Ok(());
        };
        match self.group.remove_member(member.leaf) {
            Ok(change) => {
                let commit = Payload::Commit(&change.commit).encode();
                let mut recipients: Vec<GuestId> = self.members.keys().copied().collect();
                if kicked {
                    recipients.push(guest);
                }
                lock(&self.ctx.pending).take();
                let keys = self.group.media_keys().map_err(crypto("MLS"))?;
                self.ctx.install(change.epoch, &keys);
                self.install_chat_key(true);
                for other in recipients {
                    self.mls(other, commit.clone()).await?;
                }
            }
            Err(err) => tracing::warn!(
                guest = guest.0,
                error = %err,
                "could not remove the guest from the group"
            ),
        }
        if kicked {
            send(&self.ctx.signal, SignalMessage::Kick { peer_id: guest.0 }).await?;
        }
        let closed = lock(&self.ctx.links).guests.remove(&guest);
        if let Some(link) = closed {
            let _ = link.control.send(&ControlMessage::Bye);
            link.sender
                .connection()
                .close(if kicked { "kicked" } else { "left the room" });
        }
        self.ctx.endpoint.revoke(&member.key);
        self.connecting.remove(&guest);
        self.ctx.input.remove_guest(guest);
        self.ctx.voice_state(guest, false);
        lock(&self.ctx.core.guests).remove(&guest);
        lock(&self.ctx.core.input_keys).remove(&guest.0);
        lock(&self.ctx.core.chat).forget_guest(guest.0);
        lock(&self.ctx.core.images.vault).forget_guest(guest.0);
        self.ctx.update_active();
        self.ctx.broadcast_members();
        self.ctx
            .core
            .emit(SessionEvent::GuestLeft { guest, kicked });
        Ok(())
    }
}
