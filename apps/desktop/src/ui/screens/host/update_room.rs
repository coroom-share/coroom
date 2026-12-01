use super::*;

pub(super) fn update_room(app: &mut App, msg: Msg) -> Vec<Effect> {
    match msg {
        Msg::Keyboard(id, on) => return set_permissions(app, id, |p| p.keyboard_mouse = on),
        Msg::PadOn(id, on) => {
            if !on {
                return set_permissions(app, id, |p| p.gamepad_slot = None);
            }
            let max = coroom_session::input::max_gamepads();
            let free = pad_choices(app.settings.input.preferred_slot, max)
                .into_iter()
                .filter_map(|slot| slot.0)
                .find(|slot| !slot_taken(app, id, *slot));
            match free {
                Some(slot) => return set_permissions(app, id, |p| p.gamepad_slot = Some(slot)),
                None => app.toast(Tone::Warning, t!("host-without-slots-free")),
            }
        }
        Msg::Pad(id, slot) => {
            if slot.0.is_some_and(|wanted| slot_taken(app, id, wanted)) {
                app.toast(Tone::Warning, t!("host-slot-already-is-other", slot = slot));
                return Vec::new();
            }
            return set_permissions(app, id, |p| p.gamepad_slot = slot.0);
        }
        Msg::PadMode(id, mode) => return set_permissions(app, id, |p| p.gamepad_raw = mode.0),
        Msg::GuestVoice(id, on) => return set_permissions(app, id, |p| p.voice = on),
        Msg::Hear(id, hear) => {
            if let Some(room) = app.host.room.as_mut() {
                if hear {
                    room.muted.remove(&id);
                } else {
                    room.muted.insert(id);
                }
                let mut effects = vec![Effect::SetVoiceMuted {
                    host: true,
                    source: id.0,
                    muted: !hear,
                }];
                if let Some(status) = guest(app, id) {
                    let name = status.name.clone();
                    app.settings.audio.set_voice_muted(&name, !hear);
                    effects.extend(app.settings_changed());
                }
                return effects;
            }
        }
        Msg::Volume(id, percent) => {
            if let Some(room) = app.host.room.as_mut() {
                let percent = percent.min(MAX_VOICE_VOLUME);
                room.volumes.insert(id, percent);
                return vec![Effect::SetVoiceGain {
                    host: true,
                    source: id.0,
                    gain: voice_gain(percent),
                }];
            }
        }
        Msg::VolumeDone(id) => {
            if let Some(room) = app.host.room.as_ref()
                && let Some(status) = guest(app, id)
            {
                let name = status.name.clone();
                app.settings.audio.set_voice_volume(&name, room.volume(id));
                return app.settings_changed();
            }
        }
        Msg::GuestMenu(id, action) => {
            return update(
                app,
                match action {
                    GuestAction::Keyboard(on) => Msg::Keyboard(id, on),
                    GuestAction::Pad(on) => Msg::PadOn(id, on),
                    GuestAction::Voice(on) => Msg::GuestVoice(id, on),
                    GuestAction::Safety => Msg::Safety(id),
                    GuestAction::Handoff => Msg::Handoff(id),
                    GuestAction::Kick => Msg::Kick(id),
                },
            );
        }
        Msg::Handoff(id) => {
            if app.host.handoff.is_none()
                && let Some(status) = guest(app, id)
                && status.can_host
            {
                app.dialog = Some(Dialog::OfferHandoff {
                    guest: id,
                    name: status.name.clone(),
                });
            }
        }
        Msg::MicVolume(percent) => {
            app.settings.audio.mic_volume = percent.min(MAX_VOICE_VOLUME);
            if app.host.room.is_some() {
                return vec![Effect::SetMicGain {
                    host: true,
                    gain: voice_gain(app.settings.audio.mic_volume),
                }];
            }
        }
        Msg::MicVolumeDone => return app.settings_changed(),
        Msg::SelfMute(muted) => {
            if let Some(room) = app.host.room.as_mut() {
                room.voice.mic_muted = muted;
                room.mute_pending = Some(muted);
                return vec![Effect::SetMicMuted { host: true, muted }];
            }
        }
        Msg::CancelHandoff => {
            if app.host.handing_over {
                return Vec::new();
            }
            if let Some((guest, name)) = app.host.handoff.take() {
                app.toast(
                    Tone::Info,
                    t!(
                        "host-already-not-them-you-hand-over-room",
                        name = name.as_str()
                    ),
                );
                return vec![Effect::CancelHandoff(guest)];
            }
        }
        Msg::Kick(id) => {
            if let Some(status) = guest(app, id) {
                app.dialog = Some(Dialog::Kick {
                    guest: id,
                    name: status.name.clone(),
                });
            }
        }
        Msg::Safety(id) => {
            if let Some(status) = guest(app, id) {
                app.dialog = Some(Dialog::SafetyNumber {
                    name: status.name.clone(),
                    fingerprint: status.fingerprint.clone(),
                    number: status.safety_number.to_string(),
                });
            }
        }
        Msg::Invite(user) => {
            return app.update(Message::Home(crate::ui::screens::home::Msg::Invite(user)));
        }
        Msg::AllowJoin(user) => {
            if dismiss_join_request(app, user).is_some() {
                return app.update(Message::Home(crate::ui::screens::home::Msg::Invite(user)));
            }
        }
        Msg::DeclineJoin(user) => {
            if dismiss_join_request(app, user).is_some() && app.host.room.is_some() {
                return vec![Effect::DeclineJoin(user)];
            }
        }
        Msg::ChangeSource(open) => {
            if app.host.room.is_some() && app.host.changing_source != open {
                cue(if open { Cue::Open } else { Cue::Close });
            }
            return change_source(app, open);
        }
        Msg::ApplySource => return apply_source(app),
        Msg::Expand(person) => {
            let (motion, now) = (app.motion(), app.now);
            let fold = app.host.motion.people.entry(person).or_default();
            let open = !fold.is_open();
            fold.set(open, motion, now);
            cue(if open { Cue::Open } else { Cue::Close });
        }
        _ => {}
    }
    Vec::new()
}
