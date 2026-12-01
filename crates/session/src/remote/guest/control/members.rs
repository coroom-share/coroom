use std::sync::atomic::Ordering;

use coroom_transport::proto::control::{ControlMessage, Member};
use tracing::debug;

use super::super::super::{Core, RoomMember, SessionEvent, lock};

pub(super) fn on_members(core: &Core, members: Vec<Member>) {
    if !ControlMessage::members_within_limits(&members) {
        debug!("member list out of limits; ignored");
        return;
    }
    let own = core.own_leaf.load(Ordering::Acquire);
    let (host_name, host_user, host_avatar) = {
        let link = lock(&core.link);
        (link.host_name.clone(), link.host_user, link.host_avatar)
    };
    let members = members
        .into_iter()
        .map(|member| {
            let host = member.guest == 0 && member.name.is_empty();
            RoomMember {
                name: if host { host_name.clone() } else { member.name },
                user: if host { host_user } else { member.user },
                avatar: if host { host_avatar } else { member.avatar },
                guest: member.guest,
                you: member.leaf == own,
                leaf: member.leaf,
            }
        })
        .collect();
    core.emit(SessionEvent::Members(members));
}
