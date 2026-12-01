use super::*;

pub(super) fn guest(app: &App, id: GuestId) -> Option<&GuestStatus> {
    app.host
        .room
        .as_ref()
        .and_then(|room| room.guests.iter().find(|status| status.guest == id))
}

pub(super) fn set_permissions(
    app: &mut App,
    id: GuestId,
    change: impl FnOnce(&mut Permissions),
) -> Vec<Effect> {
    let Some(room) = app.host.room.as_mut() else {
        return Vec::new();
    };
    let Some(status) = room.guests.iter_mut().find(|status| status.guest == id) else {
        return Vec::new();
    };
    change(&mut status.permissions);
    vec![Effect::SetPermissions(id, status.permissions)]
}

pub(super) fn slot_taken(app: &App, id: GuestId, slot: u8) -> bool {
    app.host.room.as_ref().is_some_and(|room| {
        room.guests
            .iter()
            .any(|g| g.guest != id && g.permissions.gamepad_slot == Some(slot))
    })
}

pub fn update(app: &mut App, msg: Msg) -> Vec<Effect> {
    match msg {
        Msg::Mode(mode) => return set_mode(app, mode),
        Msg::Target(TargetOption(target)) => app.host.target = Some(target),
        Msg::AppAudio(key, name, on) => {
            let key = normalize(&key);
            let excluded = &mut app.settings.audio.excluded_apps;
            excluded.retain(|known| normalize(&known.key) != key);
            if !on {
                excluded.push(RememberedApp { key, name });
            }
            let mut effects = app.settings_changed();
            if app.host.room.is_some() && !app.host.source_changed() {
                effects.push(Effect::SetAppAudio(
                    app.host.game_capture(&app.settings.audio.excluded_apps),
                ));
            }
            return effects;
        }
        Msg::AudioOpen(open) => app.host.audio_open = open,
        Msg::Voice(voice) => {
            app.settings.audio.host_voice = voice;
            return app.settings_changed();
        }
        Msg::GuestsMuted(muted) => {
            app.settings.room.guests_muted = muted;
            return app.settings_changed();
        }
        Msg::Pick => {
            if app.host.picking || app.host.starting || app.host.switching.is_some() {
                return Vec::new();
            }
            app.host.picking = true;
            return vec![Effect::PickShare(app.host.source())];
        }
        Msg::Mark(user, marked) => {
            if marked {
                app.host.invite.insert(user);
            } else {
                app.host.invite.remove(&user);
            }
        }
        Msg::ReloadFriends => {
            if !app.friends.is_loading() {
                app.friends = Load::Loading;
                return vec![Effect::LoadFriends];
            }
        }
        Msg::Preset(preset) => return change_video(app, false, |video| preset.apply(video)),
        Msg::Advanced(open) => app.host.advanced = open,
        Msg::Resolution(choice) => {
            return change_video(app, true, |video| video.max_resolution = choice.value);
        }
        Msg::Fps(fps) => return change_video(app, true, |video| video.fps = fps),
        Msg::Codec(choice) => return change_video(app, true, |video| video.codec = choice.value),
        Msg::Encoder(choice) => {
            return change_video(app, true, |video| video.encoder = choice.value);
        }
        Msg::Chroma444(on) => return change_video(app, true, |video| video.chroma_444 = on),
        Msg::Hdr(on) => return change_video(app, true, |video| video.hdr = on),
        Msg::Start => return start(app),
        Msg::StopSharing => {
            let host = &mut app.host;
            if host.room.is_none() || host.switching.is_some() {
                return Vec::new();
            }
            host.mode = ShareMode::Nothing;
            host.target = None;
            host.picked = None;
            set_changing(app, false);
            return apply_source(app);
        }
        Msg::StartSharing => {
            if app.host.room.is_none() {
                return Vec::new();
            }
            if !app.host.changing_source {
                cue(Cue::Open);
            }
            set_changing(app, true);
            return set_mode(app, ShareMode::Screen);
        }
        Msg::CopyCode => {
            if let Some(code) = app.host.room.as_ref().and_then(|room| room.code.clone()) {
                app.host.motion.copied_at = Some(app.now);
                return app.update(Message::Copy(code));
            }
        }
        Msg::Stop => app.dialog = Some(Dialog::StopSharing),
        Msg::AutomaticEncoder => return use_automatic_encoder(app),
        Msg::Pause(paused) => {
            if let Some(room) = app.host.room.as_mut() {
                room.paused = paused;
                return vec![Effect::PauseInput(paused)];
            }
        }
        msg => return update_room(app, msg),
    }
    Vec::new()
}
