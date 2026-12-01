use super::*;

#[test]
fn choosing_a_preset_applies_it_and_saves() {
    let mut app = app();
    assert_eq!(app.settings.video.preset, QualityPreset::Balanced);
    let effects = app.update(Message::Host(Msg::Preset(QualityPreset::MinLatency)));
    assert!(effects.is_empty(), "sin sala, nada en vivo: {effects:?}");
    let video = &app.settings.video;
    assert_eq!(video.preset, QualityPreset::MinLatency);
    assert_eq!((video.max_resolution, video.fps), (Resolution::P1080, 60));
    assert_eq!(app.flush_settings(), Some(Effect::SaveSettings));
    app.update(Message::Host(Msg::Preset(QualityPreset::MaxQuality)));
    assert_eq!(app.settings.video.fps, 120);
    assert!(app.settings.video.chroma_444);
    assert!(app.toasts.is_empty(), "sin sala no hay «próxima sala»");
}

#[test]
fn touching_advanced_makes_the_preset_custom() {
    let mut app = app();
    app.update(Message::Host(Msg::Fps(60)));
    assert_eq!(
        app.settings.video.preset,
        QualityPreset::Balanced,
        "sin cambio"
    );
    for msg in [
        Msg::Fps(120),
        Msg::Resolution(pick(Resolution::P1440, "1440p")),
        Msg::Codec(pick(CodecChoice::Hevc, "HEVC")),
        Msg::Encoder(pick(EncoderChoice::Software, "software")),
        Msg::Chroma444(true),
        Msg::Hdr(true),
    ] {
        app.update(Message::Host(Msg::Preset(QualityPreset::Balanced)));
        assert!(app.update(Message::Host(msg.clone())).is_empty(), "{msg:?}");
        assert_eq!(app.settings.video.preset, QualityPreset::Custom, "{msg:?}");
    }
}

#[test]
fn with_the_room_open_live_options_apply_and_the_rest_wait() {
    let mut app = app();
    open_room(&mut app);
    app.toasts.clear();
    assert_eq!(
        app.update(Message::Host(Msg::Codec(pick(CodecChoice::Av1, "AV1")))),
        [Effect::SetEncoding]
    );
    assert_eq!(
        app.update(Message::Host(Msg::Fps(30))),
        [Effect::SetEncoding],
        "los fps van en vivo"
    );
    assert_eq!(
        app.update(Message::Host(Msg::Resolution(pick(
            Resolution::P720,
            "720p"
        )))),
        [Effect::SetEncoding],
        "la resolución va en vivo"
    );
    assert!(app.toasts.is_empty(), "lo en vivo no avisa de nada");
    assert!(app.update(Message::Host(Msg::Chroma444(true))).is_empty());
    assert!(
        app.toasts
            .iter()
            .any(|t| t.text == "Saved for the next room")
    );
    app.toasts.clear();
    app.update(Message::Host(Msg::Chroma444(false)));
    app.toasts.clear();
    assert_eq!(
        app.update(Message::Host(Msg::Preset(QualityPreset::MaxQuality))),
        [Effect::SetEncoding]
    );
    assert_eq!(app.toasts.len(), 1, "{:?}", app.toasts);
    assert_eq!(app.flush_settings(), Some(Effect::SaveSettings));
    app.toasts.clear();
    assert!(app.update(Message::Host(Msg::Fps(120))).is_empty());
    assert!(app.toasts.is_empty());
}

#[test]
fn the_room_confirms_the_encoding_it_applied() {
    let mut app = app();
    open_room(&mut app);
    app.update(Message::Host(Msg::Resolution(pick(
        Resolution::P1080,
        "1080p",
    ))));
    app.update(Message::Host(Msg::Fps(30)));
    app.toasts.clear();
    app.update(Message::Event(Event::VideoChanged(Ok(()))));
    assert_eq!(app.toasts.len(), 1);
    assert_eq!(
        app.toasts[0].text,
        "Room video changed: 1080p · 30 fps · Automatic."
    );
}

#[test]
fn the_when_summary_comes_from_the_settings_model() {
    let summary = when_summary();
    assert!(summary.starts_with("Immediately: "), "{summary}");
    assert!(summary.contains("In the next room: "), "{summary}");
    let mut video = Video::default();
    QualityPreset::MinLatency.apply(&mut video);
    assert_eq!(video_spec(&video), "1080p · 60 fps");
}
