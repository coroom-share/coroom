use super::*;
use crate::ui::app::{AudioDevice, Load};
use coroom_session::audio::AudioError;
use coroom_session::remote::audio::AudioIssue;

fn device(name: &str, input: bool) -> AudioDevice {
    AudioDevice {
        name: name.into(),
        description: name.into(),
        input,
        default: false,
    }
}

#[test]
fn a_lost_speaker_is_said_over_the_video_and_offers_the_devices() {
    let mut app = watching();
    app.update(Message::Event(Event::Guest(SessionEvent::Audio(
        AudioIssue::SpeakerLost(AudioError::DeviceLost),
    ))));
    let state = app.guest.as_ref().expect("guest");
    assert_eq!(state.alert(), Some(Alert::AudioLost { input: false }));
    assert!(!state.dimmed(), "the video is fine");
    assert!(app.toasts.is_empty(), "no toast: the pill says it");
    assert_eq!(
        Alert::AudioLost { input: false }.text(),
        "Audio device lost."
    );
    let (label, message) = Alert::AudioLost { input: false }.action().expect("button");
    assert_eq!(label, "Choose");
    assert_eq!(app.update(message), [Effect::LoadAudioDevices]);
    assert!(app.guest.as_ref().is_some_and(|state| state.device_menu));
    app.settings_page.audio_devices = Load::Loaded(vec![
        device("headphones", false),
        device("speakers", false),
        device("mic", true),
    ]);
    let names: Vec<&str> = device_choices(&app, false)
        .iter()
        .map(|device| device.name.as_str())
        .collect();
    assert_eq!(names, ["headphones", "speakers"]);
    let effects = app.update(Message::Guest(Msg::PickDevice(false, "speakers".into())));
    assert!(
        effects.iter().any(|effect| matches!(
            effect,
            Effect::SwitchAudioDevice { input: false, device: Some(name), .. } if name == "speakers"
        )),
        "{effects:?}"
    );
    assert_eq!(app.settings.audio.speaker.as_deref(), Some("speakers"));
    let state = app.guest.as_ref().expect("guest");
    assert_eq!(state.alert(), None);
    assert!(!state.device_menu);
}

#[test]
fn a_device_missing_from_the_start_is_still_a_toast() {
    let mut app = watching();
    app.toasts.clear();
    app.update(Message::Event(Event::Guest(SessionEvent::Audio(
        AudioIssue::MicUnavailable(AudioError::DeviceLost),
    ))));
    assert_eq!(app.guest.as_ref().and_then(State::alert), None);
    assert_eq!(app.toasts.len(), 1);
}

#[test]
fn losing_your_own_controller_is_a_short_notice() {
    let mut app = watching();
    let pad = shots::sample_pad(0x1234, 0x5678, "Sample controller", PadKind::Hid, true);
    app.update(Message::Guest(Msg::Pads(vec![pad], PadLink::default())));
    app.toasts.clear();
    app.update(Message::Guest(Msg::Pads(Vec::new(), PadLink::default())));
    let texts: Vec<&str> = app.toasts.iter().map(|toast| toast.text.as_str()).collect();
    assert_eq!(texts, ["Controller disconnected."]);
    assert_eq!(app.toasts[0].tone, Tone::Warning);
}
