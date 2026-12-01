use super::*;

pub fn on_event(app: &mut App, event: Event) -> Vec<Effect> {
    match event {
        Event::Devices(result) => {
            app.settings_page.devices = match result {
                Ok(devices) => Load::Loaded(devices),
                Err(err) => Load::Failed(err),
            };
            Vec::new()
        }
        Event::DeviceRevoked(result) => match result {
            Ok(text) => {
                app.toast(Tone::Success, text);
                app.settings_page.devices = Load::Loading;
                vec![Effect::LoadDevices]
            }
            Err(err) => {
                app.toast(Tone::Error, err);
                Vec::new()
            }
        },
        Event::Doctor(lines) => {
            app.settings_page.doctor = Load::Loaded(lines);
            Vec::new()
        }
        Event::MicLevel(result) => {
            let state = &mut app.settings_page;
            if state.mic_test.is_none() {
                return Vec::new();
            }
            match result {
                Ok(level) => {
                    state.mic_test = Some(level);
                    if !audio_visible(app) {
                        app.settings_page.mic_test = None;
                        return vec![Effect::MicTest(None)];
                    }
                    if app.settings_page.mic_test_hearing && room_open(app) {
                        return vec![start_mic_test(app)];
                    }
                }
                Err(err) => {
                    tracing::warn!(error = ?err, "the microphone test stopped");
                    state.mic_test = None;
                    state.mic_test_error = Some(match &err {
                        MicTestError::Mic(err) => {
                            tracing::warn!(
                                error = tracing::field::display(&(audio_error_text(err))),
                                "settings-test-stopped-microphone"
                            );
                            t!("settings-test-stopped-microphone").to_owned()
                        }
                        MicTestError::Speaker(err) => {
                            tracing::warn!(
                                error = tracing::field::display(&(audio_error_text(err))),
                                "settings-test-stopped-output"
                            );
                            t!("settings-test-stopped-output").to_owned()
                        }
                    });
                    return vec![Effect::MicTest(None)];
                }
            }
            Vec::new()
        }
        Event::AudioDeviceSwitched {
            input,
            device,
            previous,
            result,
        } => device_switched(app, input, device, previous, result),
        Event::AudioDevices(result) => {
            let now = app.now;
            let state = &mut app.settings_page;
            state.audio_refreshing = false;
            state.audio_answered_at = Some(now);
            match result {
                Ok(devices) => {
                    state.audio_devices = Load::Loaded(devices);
                    state.audio_updated_at = Some(now);
                    state.audio_error = None;
                }
                Err(err) => {
                    tracing::warn!(error = %err, "could not list the audio devices");
                    if matches!(state.audio_devices, Load::Loaded(_)) {
                        state.audio_error = Some(err);
                    } else {
                        state.audio_devices = Load::Failed(audio_error_text(&err));
                    }
                }
            }
            Vec::new()
        }
        _ => Vec::new(),
    }
}

pub(super) fn on(msg: Msg) -> Message {
    Message::Settings(msg)
}
