use super::*;

#[test]
fn actions_ask_for_what_they_need() {
    let mut app = open(SettingsPage::Network);
    app.settings.input.pad = PadChoice::Pad(coroom_session::input::gamepad::PadKey {
        vendor: 1,
        product: 2,
        name: "Mando".into(),
    });
    assert_eq!(
        app.update(Message::Settings(Msg::PadAuto)),
        [Effect::SetPadChoice(PadChoice::Auto)]
    );
    assert_eq!(app.settings.input.pad, PadChoice::Auto);
    assert_eq!(
        app.update(Message::Settings(Msg::ReloadDevices)),
        [Effect::LoadDevices]
    );
    assert!(
        app.update(Message::Settings(Msg::Revoke {
            id: 2,
            name: "Sobremesa".into()
        }))
        .is_empty()
    );
    assert!(matches!(
        app.dialog,
        Some(Dialog::RevokeDevice { device: 2, .. })
    ));
    assert_eq!(
        app.update(Message::ConfirmDialog),
        [Effect::RevokeDevice(2)]
    );
    assert_eq!(
        app.update(Message::Settings(Msg::CheckUpdates)),
        [Effect::CheckUpdates]
    );
}

#[test]
fn shortcuts_are_captured_and_must_not_collide() {
    let mut app = open(SettingsPage::Gamepads);
    assert_eq!(Shortcuts::default().letters().len(), 9);
    app.update(Message::Settings(Msg::Capture(Capture::Shortcut(0))));
    assert!(
        app.update(Message::Settings(Msg::KeyCaptured("k".into())))
            .is_empty()
    );
    assert_eq!(app.settings.input.shortcuts.immersive, 'K');
    app.update(Message::Settings(Msg::Capture(Capture::Shortcut(7))));
    app.update(Message::Settings(Msg::KeyCaptured("K".into())));
    assert_eq!(app.settings.input.shortcuts.pads, 'J');
    assert!(
        app.toasts
            .iter()
            .any(|toast| toast.text.contains("is already another shortcut")),
        "{:?}",
        app.toasts
    );
    app.update(Message::Settings(Msg::Capture(Capture::Shortcut(3))));
    app.update(Message::Settings(Msg::KeyCaptured("F5".into())));
    assert_eq!(app.settings.input.shortcuts.chat, 'C');
    assert_eq!(app.settings_page.capturing, None);
    app.update(Message::Settings(Msg::Capture(Capture::PushToTalk)));
    app.update(Message::Settings(Msg::KeyCaptured("CapsLock".into())));
    assert_eq!(app.settings.audio.push_to_talk_key, "CapsLock");
    app.update(Message::Settings(Msg::Capture(Capture::Shortcut(1))));
    app.update(Message::Settings(Msg::KeyCaptured("t".into())));
    assert_eq!(app.settings.input.shortcuts.release, 'T');
    app.update(Message::Settings(Msg::Capture(Capture::Shortcut(8))));
    app.update(Message::Settings(Msg::KeyCaptured("m".into())));
    assert_eq!(app.settings.input.shortcuts.video, 'I');
    app.update(Message::Settings(Msg::Capture(Capture::Shortcut(8))));
    app.update(Message::Settings(Msg::KeyCaptured("y".into())));
    assert_eq!(app.settings.input.shortcuts.video, 'Y');
    app.update(Message::Settings(Msg::Capture(Capture::Shortcut(1))));
    app.update(Message::Settings(Msg::CancelCapture));
    assert_eq!(app.settings_page.capturing, None);
    app.update(Message::Settings(Msg::ResetShortcuts));
    assert_eq!(app.settings.input.shortcuts, Shortcuts::default());
}

#[test]
fn audio_devices_refresh_every_three_seconds_while_open() {
    let mut app = open(SettingsPage::Network);
    assert_eq!(
        app.update(Message::Settings(Msg::Page(SettingsPage::Audio))),
        [Effect::LoadAudioDevices]
    );
    assert!(app.settings_page.audio_devices.is_loading());
    assert!(app.update(Message::Tick).is_empty());
    assert_eq!(next_tick(&app), None);
    app.update(Message::Event(Event::AudioDevices(Ok(vec![AudioDevice {
        name: "usb".into(),
        description: "USB".into(),
        input: true,
        default: true,
    }]))));
    let answered = app.now;
    assert_eq!(app.settings_page.audio_updated_at, Some(answered));
    assert_eq!(next_tick(&app), Some(answered + AUDIO_REFRESH));
    app.now = answered + Duration::from_secs(2);
    assert!(app.update(Message::Tick).is_empty(), "not due yet");
    app.now = answered + AUDIO_REFRESH;
    assert_eq!(app.update(Message::Tick), [Effect::LoadAudioDevices]);
    assert!(app.settings_page.audio_refreshing);
    assert!(
        matches!(app.settings_page.audio_devices, Load::Loaded(_)),
        "the previous list stays in view"
    );
    assert_eq!(
        next_tick(&app),
        None,
        "asked for, no `Tick` until the answer (never a past time)"
    );
    let failure = coroom_session::audio::AudioError::Unsupported("no PipeWire".into());
    app.update(Message::Event(Event::AudioDevices(Err(failure.clone()))));
    assert!(matches!(app.settings_page.audio_devices, Load::Loaded(_)));
    assert_eq!(app.settings_page.audio_error, Some(failure.clone()));
    let mut first = open(SettingsPage::Audio);
    first.update(Message::Event(Event::AudioDevices(Err(failure))));
    let Load::Failed(shown) = &first.settings_page.audio_devices else {
        panic!("the first list failed");
    };
    assert!(
        !shown.contains("no PipeWire"),
        "the raw error stays in the log: {shown}"
    );
    app.update(Message::Settings(Msg::Page(SettingsPage::Room)));
    app.now += Duration::from_secs(10);
    assert_eq!(next_tick(&app), None);
    assert!(app.update(Message::Tick).is_empty());
    app.page = Page::Home;
    app.settings_page.page = SettingsPage::Audio;
    assert!(
        app.update(Message::Tick).is_empty(),
        "outside Settings, never"
    );
}

#[test]
fn opening_the_server_section_asks_for_the_relay_usage() {
    let mut app = open(SettingsPage::Audio);
    assert!(
        app.update(Message::Settings(Msg::Page(SettingsPage::Network)))
            .is_empty(),
        "without an account there is no relay usage to ask for"
    );
    crate::ui::shots::signed_in(&mut app, Page::Settings);
    app.update(Message::Settings(Msg::Page(SettingsPage::Audio)));
    assert_eq!(
        app.update(Message::Settings(Msg::Page(SettingsPage::Network))),
        [Effect::LoadUsage]
    );
    assert_eq!(ago_secs(10), "just now");
    assert_eq!(ago_secs(7200), "2 h ago");
    assert_eq!(ago_secs(86_400), "yesterday");
    assert_eq!(ago_secs(86_400 * 3), "3 days ago");
    assert!(release_page("1.2.3").ends_with("/tag/v1.2.3"));
}

#[test]
fn a_missing_device_stays_visible() {
    let devices = [AudioDevice {
        name: "usb".into(),
        description: "USB".into(),
        input: true,
        default: true,
    }];
    let choices = device_choices(&devices, true, &Some("bt".into()));
    assert_eq!(choices.len(), 3);
    assert!(choices[2].label.contains("bt"), "{}", choices[2].label);
    assert_eq!(device_choices(&devices, false, &None).len(), 1);
}
