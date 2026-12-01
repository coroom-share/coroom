use super::*;

pub(super) fn handoff_reply(
    app: &mut App,
    guest: GuestId,
    code: Option<String>,
    effects: &mut Vec<Effect>,
) {
    let pending = app
        .host
        .handoff
        .clone()
        .filter(|(offered, _)| *offered == guest && !app.host.handing_over);
    let Some((_, name)) = pending else {
        if code.is_some() && !app.host.handing_over {
            effects.push(Effect::CancelHandoff(guest));
        }
        return;
    };
    match code {
        Some(code) => {
            app.host.handing_over = true;
            app.toast(
                Tone::Info,
                t!("host-handing-over-room-a", name = name.as_str()),
            );
            effects.push(Effect::HandOver {
                code,
                host_name: name,
            });
        }
        None => {
            app.host.handoff = None;
            app.toast(
                Tone::Info,
                t!("host-name-not-accepted-room", name = name.as_str()),
            );
        }
    }
}

pub(super) fn guest_left(app: &mut App, guest: GuestId, kicked: bool, effects: &mut Vec<Effect>) {
    let now = app.now;
    let Some(room) = app.host.room.as_mut() else {
        return;
    };
    if let Some(index) = room.guests.iter().position(|status| status.guest == guest) {
        app.host.motion.leaving.push(LeavingGuest {
            status: room.guests[index].clone(),
            index,
            since: now,
        });
    }
    let name = room
        .guests
        .iter()
        .find(|status| status.guest == guest)
        .map_or_else(|| t!("host-guest", valor = guest.0), |s| s.name.clone());
    room.guests.retain(|status| status.guest != guest);
    if room.muted.remove(&guest) {
        effects.push(Effect::SetVoiceMuted {
            host: true,
            source: guest.0,
            muted: false,
        });
    }
    if room.volumes.remove(&guest).is_some() {
        effects.push(Effect::SetVoiceGain {
            host: true,
            source: guest.0,
            gain: voice_gain(DEFAULT_VOICE_VOLUME),
        });
    }
    if !app.host.handing_over
        && app
            .host
            .handoff
            .as_ref()
            .is_some_and(|(offered, _)| *offered == guest)
    {
        app.host.handoff = None;
    }
    app.toast(
        Tone::Neutral,
        if kicked {
            t!("host-name-has-been-kicked-keys", name = name)
        } else {
            t!("host-name-has-left-room", name = name)
        },
    );
}
