use super::*;

pub(super) fn update_voice(app: &mut App, msg: Msg) -> Vec<Effect> {
    let now = app.now;
    let Some(state) = app.guest.as_mut() else {
        return Vec::new();
    };
    match msg {
        Msg::ToggleSoundMenu => {
            state.sound_menu = !state.sound_menu;
            state.reveal_bar(now);
        }
        Msg::Hear(leaf, hear) => {
            if hear {
                state.muted.remove(&leaf);
            } else {
                state.muted.insert(leaf);
            }
            let mut effects = vec![Effect::SetVoiceMuted {
                host: false,
                source: leaf,
                muted: !hear,
            }];
            if let Some(member) = state
                .members
                .iter()
                .find(|member| member.leaf == leaf && !member.you)
            {
                let name = member.name.clone();
                app.settings.audio.set_voice_muted(&name, !hear);
                effects.extend(app.settings_changed());
            }
            return effects;
        }
        Msg::Volume(leaf, percent) => {
            if state
                .members
                .iter()
                .any(|member| member.leaf == leaf && member.you)
            {
                return Vec::new();
            }
            let percent = percent.min(MAX_VOICE_VOLUME);
            state.volumes.insert(leaf, percent);
            return vec![Effect::SetVoiceGain {
                host: false,
                source: leaf,
                gain: voice_gain(percent),
            }];
        }
        Msg::VolumeDone(leaf) => {
            if let Some(member) = state
                .members
                .iter()
                .find(|member| member.leaf == leaf && !member.you)
            {
                let name = member.name.clone();
                let percent = state.volume(leaf);
                app.settings.audio.set_voice_volume(&name, percent);
                return app.settings_changed();
            }
        }
        Msg::GameVolume(percent) => {
            let percent = percent.min(MAX_VOICE_VOLUME);
            state.game_volume = percent;
            return vec![Effect::SetGameGain {
                gain: voice_gain(percent),
            }];
        }
        Msg::GameVolumeDone => {
            app.settings.audio.game_volume = state.game_volume;
            return app.settings_changed();
        }
        Msg::ToggleMic => return vec![Effect::ToggleMic],
        Msg::MicVolume(percent) => {
            app.settings.audio.mic_volume = percent.min(MAX_VOICE_VOLUME);
            return vec![Effect::SetMicGain {
                host: false,
                gain: voice_gain(app.settings.audio.mic_volume),
            }];
        }
        Msg::MicVolumeDone => return app.settings_changed(),
        Msg::ToggleGame => return vec![Effect::ToggleGameAudio],
        _ => {}
    }
    Vec::new()
}
