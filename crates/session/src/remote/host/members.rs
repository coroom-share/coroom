use std::sync::atomic::Ordering;

use coroom_transport::proto::control::{ControlMessage, MEMBERS_MAX, Member as WireMember};

use super::ctx::HostCtx;
use super::{permissions_message, truncate_name};
use crate::GuestId;
use crate::remote::lock;

impl HostCtx {
    pub(super) fn broadcast_members(&self) {
        let members: Vec<WireMember> = std::iter::once(WireMember {
            guest: 0,
            leaf: self.core.host_leaf.load(Ordering::Acquire),
            name: String::new(),
            user: 0,
            avatar: None,
        })
        .chain(lock(&self.core.guests).values().map(|status| WireMember {
            guest: status.guest.0,
            leaf: status.leaf,
            name: truncate_name(&status.name),
            user: status.user,
            avatar: status.avatar,
        }))
        .take(MEMBERS_MAX)
        .collect();
        self.broadcast(&ControlMessage::Members { members });
    }

    pub(super) fn send_to_guest(&self, guest: GuestId, message: &ControlMessage) {
        let controls = lock(&self.links).guest_controls();
        for (_, control) in controls.iter().filter(|(id, _)| *id == guest) {
            let _ = control.send(message);
        }
    }

    pub(super) fn send_permissions(&self, guest: GuestId) {
        let Some(permissions) = lock(&self.core.guests)
            .get(&guest)
            .map(|status| status.permissions)
        else {
            return;
        };
        let controls = lock(&self.links).guest_controls();
        for (_, control) in controls.iter().filter(|(id, _)| *id == guest) {
            let _ = control.send(&permissions_message(permissions));
            let _ = control.send(&ControlMessage::VoicePermission {
                allowed: permissions.voice,
            });
        }
        if !permissions.voice {
            self.voice_state(guest, false);
        }
    }

    pub(super) fn voice_state(&self, guest: GuestId, speaking: bool) {
        let was = self.core.audio.talkers().contains(&guest.0);
        if was == speaking {
            return;
        }
        self.core.audio.set_talker(guest.0, speaking);
        let message = ControlMessage::VoiceState {
            guest: guest.0,
            speaking,
        };
        for (id, control) in lock(&self.links).guest_controls() {
            if id != guest {
                let _ = control.send(&message);
            }
        }
    }
}
