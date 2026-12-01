#[path = "common/settings.rs"]
mod support;

use support::*;

#[test]
fn rows_keep_their_size_on_the_server_page() {
    let Some(mut shots) = shots() else {
        return;
    };
    steady(
        &mut shots,
        "16-settings-server",
        vec![
            ("forced relay", settings(Msg::ForceRelay(true))),
            ("UPnP", settings(Msg::PortMapping(false))),
            ("an invalid port", settings(Msg::Port("80".into()))),
            ("a valid port", settings(Msg::Port("47000".into()))),
        ],
    );
    steady(
        &mut shots,
        "16-settings-no-server",
        vec![(
            "the server comes back",
            Box::new(|app: &mut App| {
                app.update(Message::Event(Event::ServerStatus {
                    rtt_ms: Some(30.0),
                    online: true,
                }));
            }),
        )],
    );
}

#[test]
fn rows_keep_their_size_on_the_audio_page() {
    let Some(mut shots) = shots() else {
        return;
    };
    steady(
        &mut shots,
        "17-settings-audio",
        vec![
            (
                "output",
                settings(Msg::Speaker(pick(
                    Some("builtin-speakers".into()),
                    "Altavoces integrados",
                ))),
            ),
            (
                "microphone",
                settings(Msg::Microphone(pick(None, "Sistema"))),
            ),
            ("voice volume", settings(Msg::MicVolume(150))),
            ("noise suppression", settings(Msg::NoiseSuppression(false))),
            ("push to talk", settings(Msg::PushToTalk(false))),
            ("share the microphone", settings(Msg::HostVoice(false))),
            ("game volume", settings(Msg::GameVolume(0))),
            ("the test starts", settings(Msg::MicTest(true))),
            (
                "test level",
                Box::new(|app: &mut App| {
                    app.update(Message::Event(Event::MicLevel(Ok(0.95))));
                }),
            ),
            ("the test stops", settings(Msg::MicTest(false))),
            (
                "a new list arrives",
                Box::new(|app: &mut App| {
                    app.now += Duration::from_secs(70);
                    app.update(Message::Event(Event::AudioDevices(Ok(vec![
                        AudioDevice {
                            name: "usb-headset".into(),
                            description: "Auriculares USB".into(),
                            input: false,
                            default: true,
                        },
                        AudioDevice {
                            name: "hdmi".into(),
                            description: "HDMI output of the example graphics card".into(),
                            input: false,
                            default: false,
                        },
                    ]))));
                }),
            ),
            (
                "the list cannot be refreshed",
                Box::new(|app: &mut App| {
                    app.now += Duration::from_secs(3);
                    app.update(Message::Event(Event::AudioDevices(Err(
                        coroom_session::audio::AudioError::Unsupported("no PipeWire".into()),
                    ))));
                }),
            ),
        ],
    );
}

#[test]
fn rows_keep_their_size_on_the_video_room_and_notification_pages() {
    let Some(mut shots) = shots() else {
        return;
    };
    steady(
        &mut shots,
        "17-settings-video",
        vec![
            (
                "preset",
                video(host::Msg::Preset(QualityPreset::MinLatency)),
            ),
            (
                "codec",
                video(host::Msg::Codec(host::Pick {
                    value: CodecChoice::Av1,
                    label: "AV1".into(),
                })),
            ),
            ("4:4:4", video(host::Msg::Chroma444(true))),
            ("HDR", video(host::Msg::Hdr(true))),
            ("fps", video(host::Msg::Fps(120))),
            ("VSync", settings(Msg::Vsync(false))),
            ("decoder", settings(Msg::SoftwareDecoder(true))),
        ],
    );
    steady(
        &mut shots,
        "18-settings-room",
        vec![
            ("muted guests", settings(Msg::GuestsMuted(true))),
            ("who speaks", settings(Msg::TalkingOverlay(false))),
        ],
    );
    steady(
        &mut shots,
        "18-settings-notifications",
        vec![
            (
                "a tone",
                settings(Msg::Tone(
                    SoundEvent::MemberJoined,
                    pick(ToneOption::Off, ""),
                )),
            ),
            ("volume", settings(Msg::NotificationVolume(0))),
            ("interface sounds", settings(Msg::InterfaceSounds(true))),
            ("bubble", settings(Msg::ChatBubbles(false))),
            ("notification", settings(Msg::ChatNotifications(false))),
        ],
    );
}

#[test]
fn rows_keep_their_size_on_the_remaining_pages() {
    let Some(mut shots) = shots() else {
        return;
    };
    steady(
        &mut shots,
        "19-settings-controllers",
        vec![
            ("the last you connect", settings(Msg::PadAuto)),
            ("slot", settings(Msg::PreferredSlot(pick(2, "Ranura 2")))),
        ],
    );
    steady(
        &mut shots,
        "19-settings-shortcuts",
        vec![
            ("cancel", settings(Msg::CancelCapture)),
            (
                "change push to talk",
                settings(Msg::Capture(Capture::PushToTalk)),
            ),
            ("new key", settings(Msg::KeyCaptured("CapsLock".into()))),
            ("change one", settings(Msg::Capture(Capture::Shortcut(4)))),
            ("reset", settings(Msg::ResetShortcuts)),
        ],
    );
    steady(
        &mut shots,
        "20-settings-appearance",
        vec![
            ("dark", settings(Msg::Theme(ThemeChoice::Dark))),
            ("accent", settings(Msg::Accent("purple".into()))),
            ("motion", settings(Msg::Motion(MotionChoice::Reduced))),
            ("always full", settings(Msg::Motion(MotionChoice::Full))),
        ],
    );
    steady(
        &mut shots,
        "21-settings-about",
        vec![("no version checks", settings(Msg::UpdateChecks(false)))],
    );
}
