use super::*;

pub(super) fn room_open(app: &App) -> bool {
    app.host.room.is_some() || app.guest.is_some()
}

pub(super) fn mic_test(app: &App) -> MicTest {
    let audio = &app.settings.audio;
    MicTest {
        mic: audio.microphone.clone(),
        speaker: audio.speaker.clone(),
        hear: app.settings_page.mic_test_hear && !room_open(app),
        gain: voice_gain(audio.mic_volume),
        noise: audio.noise_quality.processing(),
    }
}

pub(super) fn start_mic_test(app: &mut App) -> Effect {
    let test = mic_test(app);
    app.settings_page.mic_test_hearing = test.hear;
    Effect::MicTest(Some(test))
}

pub(super) fn switch_device(
    app: &mut App,
    input: bool,
    device: Option<String>,
    previous: Option<String>,
) -> Vec<Effect> {
    let mut effects = app.settings_changed();
    let host = app.host.room.is_some();
    if host || app.guest.is_some() {
        effects.push(Effect::SwitchAudioDevice {
            host,
            input,
            device,
            previous,
        });
    }
    effects
}

pub(super) fn device_switched(
    app: &mut App,
    input: bool,
    device: Option<String>,
    previous: Option<String>,
    result: Result<(), DeviceSwitchError>,
) -> Vec<Effect> {
    let err = match result {
        Ok(()) => return Vec::new(),
        Err(DeviceSwitchError::NotRunning) => {
            app.toast(
                Tone::Info,
                if input {
                    t!("settings-microphone-for-next")
                } else {
                    t!("settings-output-for-next")
                },
            );
            return Vec::new();
        }
        Err(err) => err,
    };
    tracing::warn!(error = %err, input, "could not switch the audio device in the room");
    let reason = match &err {
        DeviceSwitchError::Open(err) => audio_error_text(err),
        DeviceSwitchError::Incompatible => t!("settings-output-other-type").to_owned(),
        DeviceSwitchError::Timeout | DeviceSwitchError::NotRunning => {
            t!("settings-change-without-response").to_owned()
        }
    };
    app.toast(
        Tone::Error,
        if input {
            {
                tracing::warn!(
                    error = tracing::field::display(&(reason)),
                    "settings-could-not-use-microphone"
                );
                t!("settings-could-not-use-microphone").to_owned()
            }
        } else {
            {
                tracing::warn!(
                    error = tracing::field::display(&(reason)),
                    "settings-could-not-use-output"
                );
                t!("settings-could-not-use-output").to_owned()
            }
        },
    );
    let audio = &mut app.settings.audio;
    let chosen = if input {
        &mut audio.microphone
    } else {
        &mut audio.speaker
    };
    if *chosen != device {
        return Vec::new();
    }
    *chosen = previous;
    let mut effects = app.settings_changed();
    if app.settings_page.mic_test.is_some() && (input || app.settings_page.mic_test_hearing) {
        effects.push(start_mic_test(app));
    }
    effects
}
