use super::*;

pub(super) fn talking_now(state: &State) -> Vec<u32> {
    let Some(audio) = state
        .stats
        .as_ref()
        .and_then(|stats| stats.summary.audio.as_ref())
    else {
        return Vec::new();
    };
    let mut members: Vec<&RoomMember> = state.members.iter().filter(|m| !m.you).collect();
    members.sort_by_key(|member| member_order(member));
    members
        .into_iter()
        .filter(|member| audio.speaking.contains(&talker_label(member.guest)))
        .map(|member| member.guest)
        .collect()
}

pub fn talk_order(before: &[u32], now: &[u32]) -> Vec<u32> {
    let mut order: Vec<u32> = before
        .iter()
        .copied()
        .filter(|guest| now.contains(guest))
        .collect();
    for guest in now {
        if !order.contains(guest) {
            order.push(*guest);
        }
    }
    order
}

pub fn talking_members(state: &State) -> Vec<&RoomMember> {
    talk_order(&state.talk_order, &talking_now(state))
        .iter()
        .filter_map(|guest| {
            state
                .members
                .iter()
                .find(|member| !member.you && member.guest == *guest)
        })
        .collect()
}

pub fn talking_names(state: &State) -> Vec<&str> {
    talking_members(state)
        .into_iter()
        .map(|member| member.name.as_str())
        .collect()
}

pub(super) fn member_talks(state: &State, member: &RoomMember) -> bool {
    let Some(stats) = state.stats.as_ref() else {
        return false;
    };
    if member.you {
        return stats.speaking;
    }
    let label = talker_label(member.guest);
    stats
        .summary
        .audio
        .as_ref()
        .is_some_and(|audio| audio.speaking.contains(&label))
}

pub(super) fn member_order(member: &RoomMember) -> u8 {
    if member.you {
        0
    } else if member.guest == 0 {
        1
    } else {
        2
    }
}
