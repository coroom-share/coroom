use super::*;

pub(super) fn choose_tone(app: &mut App, event: SoundEvent, option: ToneOption) -> Vec<Effect> {
    let state = &mut app.settings_page;
    if state
        .sound_error
        .as_ref()
        .is_some_and(|(at, _)| *at == event)
    {
        state.sound_error = None;
    }
    let sound = app.settings.notifications.sound_mut(event);
    sound.tone = match option {
        ToneOption::Pick => {
            if state.sound_picking.is_some() {
                return Vec::new();
            }
            state.sound_picking = Some(event);
            return vec![Effect::PickSound(event)];
        }
        ToneOption::File if sound.file.is_none() => return Vec::new(),
        ToneOption::File => SoundChoice::File,
        ToneOption::Off => SoundChoice::Off,
        ToneOption::Tone(tone) => SoundChoice::Tone(tone),
    };
    let on = sound.is_on();
    let mut effects = app.settings_changed();
    if on {
        effects.push(Effect::Sound(event));
    }
    effects
}

pub(super) fn sound_picked(
    app: &mut App,
    event: SoundEvent,
    picked: Result<Option<PathBuf>, String>,
) -> Vec<Effect> {
    let state = &mut app.settings_page;
    state.sound_picking = None;
    let file = match picked {
        Ok(None) => return Vec::new(),
        Ok(Some(file)) => file,
        Err(error) => {
            state.sound_error = Some((event, error));
            return Vec::new();
        }
    };
    state.sound_error = None;
    let sound = app.settings.notifications.sound_mut(event);
    sound.file = Some(file);
    sound.tone = SoundChoice::File;
    let mut effects = app.settings_changed();
    effects.push(Effect::Sound(event));
    effects
}

pub(super) fn key_captured(app: &mut App, name: String) -> Vec<Effect> {
    let Some(capture) = app.settings_page.capturing.take() else {
        return Vec::new();
    };
    match capture {
        Capture::PushToTalk => {
            if coroom_session::input::keymap::keycode_from_name(&name).is_none() {
                app.toast(
                    Tone::Warning,
                    t!("settings-key-not-works-for-talk", name = name),
                );
                return Vec::new();
            }
            app.settings.audio.push_to_talk_key = name;
        }
        Capture::Shortcut(index) => {
            let letter = name.chars().next().filter(|_| name.chars().count() == 1);
            let Some(letter) = letter.filter(char::is_ascii_alphabetic) else {
                app.toast(Tone::Warning, t!("settings-shortcuts-use-letter"));
                return Vec::new();
            };
            let mut shortcuts = app.settings.input.shortcuts.clone();
            let letter = letter.to_ascii_uppercase();
            *shortcuts.letter_mut(index) = letter;
            if !shortcuts.is_valid() {
                app.toast(
                    Tone::Warning,
                    t!("settings-already-is-other-shortcut", letter = letter),
                );
                return Vec::new();
            }
            app.settings.input.shortcuts = shortcuts;
        }
    }
    app.settings_changed()
}

pub(super) fn set_port(app: &mut App, text: String) -> bool {
    let settings = &mut app.settings;
    let digits: String = text.chars().filter(char::is_ascii_digit).take(5).collect();
    app.settings_page.port_error = None;
    if digits.is_empty() {
        settings.network.local_port = 0;
    } else {
        match digits.parse::<u16>() {
            Ok(port) if port == 0 || port >= 1024 => settings.network.local_port = port,
            _ => {
                app.settings_page.port_error = Some(t!("settings-port-1024-a-65535").to_owned());
                app.settings_page.port = Some(digits);
                return false;
            }
        }
    }
    app.settings_page.port = Some(digits);
    true
}

pub(super) fn set_noise_quality(app: &mut App, quality: NoiseQuality) -> Vec<Effect> {
    app.settings.audio.noise_quality = quality;
    let mut effects = app.settings_changed();
    if app.host.room.is_some() || app.guest.is_some() {
        effects.push(Effect::SetNoiseQuality {
            host: app.host.room.is_some(),
            quality: quality.processing(),
        });
    }
    if app.settings_page.mic_test.is_some() {
        effects.push(start_mic_test(app));
    }
    effects
}

pub(super) fn set_mic_volume(app: &mut App, percent: u8) -> Vec<Effect> {
    let settings = &mut app.settings;
    settings.audio.mic_volume = percent.min(MAX_VOICE_VOLUME);
    let gain = voice_gain(settings.audio.mic_volume);
    let mut effects = Vec::new();
    if app.host.room.is_some() || app.guest.is_some() {
        effects.push(Effect::SetMicGain {
            host: app.host.room.is_some(),
            gain,
        });
    }
    if app.settings_page.mic_test.is_some() {
        effects.push(start_mic_test(app));
    }
    effects
}
