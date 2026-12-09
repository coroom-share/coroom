use super::*;

pub fn update(app: &mut App, msg: Msg) -> Vec<Effect> {
    let settings = &mut app.settings;
    match msg {
        Msg::Page(page) => {
            app.settings_page.page = page;
            app.settings_page.capturing = None;
            return page_effects(app, page);
        }
        Msg::ReloadDevices => {
            app.settings_page.devices = Load::Loading;
            return vec![Effect::LoadDevices];
        }
        Msg::Revoke { id, name } => {
            app.dialog = Some(Dialog::RevokeDevice { device: id, name });
            return Vec::new();
        }
        Msg::ForceRelay(on) => settings.network.force_relay = on,
        Msg::PortMapping(on) => settings.network.port_mapping = on,
        Msg::Port(text) => {
            if !set_port(app, text) {
                return Vec::new();
            }
        }
        Msg::Peer(index) => {
            if let Some(peer) = app.settings.peers.get(index) {
                app.dialog = Some(Dialog::SafetyNumber {
                    name: peer.name.clone(),
                    fingerprint: peer.fingerprint.clone(),
                    number: peer.safety_number.clone(),
                });
            }
            return Vec::new();
        }
        Msg::Speaker(choice) => {
            let previous = std::mem::replace(&mut settings.audio.speaker, choice.value.clone());
            let mut effects = switch_device(app, false, choice.value, previous);
            if app.settings_page.mic_test.is_some() && app.settings_page.mic_test_hearing {
                effects.push(start_mic_test(app));
            }
            return effects;
        }
        Msg::Microphone(choice) => {
            let previous = std::mem::replace(&mut settings.audio.microphone, choice.value.clone());
            let mut effects = switch_device(app, true, choice.value, previous);
            if app.settings_page.mic_test.is_some() {
                effects.push(start_mic_test(app));
            }
            return effects;
        }
        Msg::HostVoice(on) => settings.audio.host_voice = on,
        Msg::PushToTalk(on) => {
            settings.audio.voice_mode = if on {
                VoiceMode::PushToTalk
            } else {
                VoiceMode::Activity
            };
        }
        Msg::NoiseSuppression(on) => settings.audio.noise_suppression = on,
        Msg::NoiseQuality(quality) => settings.audio.noise_quality = quality,
        Msg::GuestsMuted(on) => settings.room.guests_muted = on,
        Msg::Tone(event, choice) => return choose_tone(app, event, choice.value),
        Msg::SoundPicked(event, picked) => return sound_picked(app, event, picked),
        Msg::TestSound(event) => return vec![Effect::Sound(event)],
        Msg::NotificationVolume(percent) => {
            settings.notifications.volume = percent.min(100);
            return Vec::new();
        }
        Msg::NotificationVolumeDone => {
            let mut effects = app.settings_changed();
            let notifications = &app.settings.notifications;
            effects.extend(
                SoundEvent::ALL
                    .into_iter()
                    .find(|event| notifications.sound(*event).is_on())
                    .map(Effect::Sound),
            );
            return effects;
        }
        Msg::ForgetSharePermission => {
            app.host.restore_tokens = RestoreTokens::default();
            return vec![Effect::SaveRestoreTokens(RestoreTokens::default())];
        }
        Msg::ChatNotifications(on) => settings.room.chat_notifications = on,
        Msg::ChatBubbles(on) => settings.room.chat_bubbles = on,
        Msg::TalkingOverlay(on) => settings.room.talking_overlay = on,
        Msg::GameVolume(percent) => {
            let percent = percent.min(MAX_VOICE_VOLUME);
            settings.audio.game_volume = percent;
            if let Some(guest) = &mut app.guest {
                guest.game_volume = percent;
                return vec![Effect::SetGameGain {
                    gain: voice_gain(percent),
                }];
            }
            return Vec::new();
        }
        Msg::GameVolumeDone => {}
        Msg::Vsync(on) => settings.video.vsync = on,
        Msg::SoftwareDecoder(software) => {
            settings.video.decoder = if software {
                DecoderChoice::Software
            } else {
                DecoderChoice::Auto
            };
            let mut effects = app.settings_changed();
            effects.push(Effect::SetSoftwareDecoder(software));
            return effects;
        }
        Msg::InterfaceSounds(on) => settings.notifications.interface_sounds = on,
        Msg::InterfaceVolume(percent) => {
            settings.notifications.interface_volume = percent.min(100);
            return Vec::new();
        }
        Msg::InterfaceVolumeDone => {
            let effects = app.settings_changed();
            preview_cue(app, coroom_ui::sound::Cue::Confirm);
            return effects;
        }
        Msg::PreviewCue(cue) => {
            preview_cue(app, cue);
            return Vec::new();
        }
        Msg::MicTest(on) => {
            app.settings_page.mic_test_error = None;
            app.settings_page.mic_test = on.then_some(0.0);
            if !on {
                return vec![Effect::MicTest(None)];
            }
            return vec![start_mic_test(app)];
        }
        Msg::MicTestHear(hear) => {
            if room_open(app) {
                return Vec::new();
            }
            app.settings_page.mic_test_hear = hear;
            if app.settings_page.mic_test.is_some() {
                return vec![start_mic_test(app)];
            }
            return Vec::new();
        }
        Msg::MicVolume(percent) => return set_mic_volume(app, percent),
        Msg::MicVolumeDone => {}
        Msg::PadAuto => {
            settings.input.pad = PadChoice::Auto;
            let mut effects = app.settings_changed();
            effects.push(Effect::SetPadChoice(PadChoice::Auto));
            return effects;
        }
        Msg::PreferredSlot(choice) => settings.input.preferred_slot = choice.value,
        Msg::Capture(capture) => {
            app.settings_page.capturing = Some(capture);
            return Vec::new();
        }
        Msg::CancelCapture => {
            app.settings_page.capturing = None;
            return Vec::new();
        }
        Msg::KeyCaptured(name) => return key_captured(app, name),
        Msg::ResetShortcuts => settings.input.shortcuts = Shortcuts::default(),
        Msg::Theme(theme) => {
            settings.appearance.theme = theme;
            app.refresh_theme();
        }
        Msg::Accent(key) => {
            settings.appearance.accent = key;
            app.refresh_theme();
        }
        Msg::Motion(choice) => settings.appearance.motion = choice,
        Msg::CheckUpdates => return app.check_updates(true),
        Msg::UpdateChecks(on) => {
            settings.updates.check = on;
            let due = on && app.update.updater.release().is_none();
            app.schedule_update_check(due);
            if !on {
                let commands = app.update.updater.disable();
                let mut effects = app.settings_changed();
                effects.extend(app.update_commands(commands));
                return effects;
            }
        }
        Msg::UpdateInterval(choice) => settings.updates.interval_hours = choice.value,
    }
    app.settings_changed()
}
