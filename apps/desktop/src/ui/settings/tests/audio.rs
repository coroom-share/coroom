use super::*;

#[test]
fn voice_volumes_remember_only_what_differs_from_normal() {
    let mut audio = Audio::default();
    assert!(audio.voice_volumes.is_empty(), "por defecto, nadie");
    assert_eq!(audio.voice_volume("Bea"), DEFAULT_VOICE_VOLUME);
    audio.set_voice_volume("Bea", 150);
    audio.set_voice_volume("Carla", 250);
    assert_eq!(audio.voice_volume("Bea"), 150);
    assert_eq!(audio.voice_volume("Carla"), MAX_VOICE_VOLUME, "acotado");
    audio.set_voice_volume("Bea", DEFAULT_VOICE_VOLUME);
    assert_eq!(audio.voice_volumes.len(), 1, "normal is not saved");
    assert_eq!(voice_gain(50), 0.5);
    assert_eq!(voice_gain(200), 2.0);
    assert_eq!(voice_gain(255), 2.0);
    let settings = Settings {
        audio,
        ..Settings::default()
    };
    let text = toml::to_string_pretty(&settings).expect("write");
    assert!(text.contains("[audio.voice_volumes]"), "{text}");
    assert!(text.contains("Carla = 200"), "{text}");
    let loaded: Settings = toml::from_str(&text).expect("read");
    assert_eq!(loaded, settings);
    let old: Settings = toml::from_str("[audio]\nvoice = true\n").expect("read");
    assert!(old.audio.voice_volumes.is_empty());
    let edited: Settings =
        toml::from_str("[audio.voice_volumes]\nAna = 100\nBea = 230\n").expect("read");
    let sane = edited.sanitized();
    assert_eq!(sane.audio.voice_volumes.get("Ana"), None);
    assert_eq!(sane.audio.voice_volumes.get("Bea"), Some(&200));
}

#[test]
fn local_mutes_are_remembered_by_name() {
    let mut audio = Audio::default();
    assert!(!audio.voice_muted("Bea"), "por defecto, nadie");
    audio.set_voice_muted("Bea", true);
    audio.set_voice_muted("Carla", true);
    audio.set_voice_muted("Carla", false);
    assert!(audio.voice_muted("Bea") && !audio.voice_muted("Carla"));
    assert_eq!(audio.voice_muted.len(), 1);
    audio.set_voice_volume("Bea", 150);
    let settings = Settings {
        audio,
        ..Settings::default()
    };
    let text = toml::to_string_pretty(&settings).expect("write");
    let loaded: Settings = toml::from_str(&text).expect("read");
    assert_eq!(loaded, settings, "{text}");
    let old: Settings = toml::from_str("[audio]\nvoice = true\n").expect("read");
    assert!(old.audio.voice_muted.is_empty());
}

#[test]
fn the_game_volume_is_normal_by_default_and_bounded() {
    let audio = Audio::default();
    assert_eq!(audio.game_volume, DEFAULT_VOICE_VOLUME);
    let settings = Settings {
        audio: Audio {
            game_volume: 60,
            ..Audio::default()
        },
        ..Settings::default()
    };
    let text = toml::to_string_pretty(&settings).expect("write");
    assert!(text.contains("game_volume = 60"), "{text}");
    let loaded: Settings = toml::from_str(&text).expect("read");
    assert_eq!(loaded, settings);
    let old: Settings = toml::from_str("[audio]\nvoice = true\n").expect("read");
    assert_eq!(old.audio.game_volume, DEFAULT_VOICE_VOLUME);
    let edited: Settings = toml::from_str("[audio]\ngame_volume = 230\n").expect("read");
    assert_eq!(edited.sanitized().audio.game_volume, MAX_VOICE_VOLUME);
    let zero: Settings = toml::from_str("[audio]\ngame_volume = 0\n").expect("read");
    assert_eq!(zero.sanitized().audio.game_volume, 0, "zero is kept");
}

#[test]
fn quality_presets_apply_and_are_recognised() {
    let mut video = Video::default();
    assert_eq!(QualityPreset::matching(&video), QualityPreset::Balanced);
    QualityPreset::MinLatency.apply(&mut video);
    assert_eq!(video.max_resolution, Resolution::P1080);
    assert_eq!(video.preset, QualityPreset::MinLatency);
    QualityPreset::MaxQuality.apply(&mut video);
    assert_eq!(video.fps, 120);
    assert!(video.chroma_444);
    video.fps = 30;
    assert_eq!(QualityPreset::matching(&video), QualityPreset::Custom);
    let mut settings = Settings::default();
    settings.video.fps = 30;
    settings.video.preset = QualityPreset::Balanced;
    assert_eq!(settings.sanitized().video.preset, QualityPreset::Custom);
    assert_eq!(Video::when(VideoOption::Resolution), When::Live);
    assert_eq!(Video::when(VideoOption::Fps), When::Live);
    assert_eq!(Video::when(VideoOption::Chroma444), When::NextRoom);
    assert_eq!(Video::when(VideoOption::Hdr), When::NextRoom);
}
