use super::*;
use crate::ui::settings::EventSound;

#[test]
fn file_uris_become_paths() {
    assert_eq!(
        file_uri_to_path("file:///home/example/M%C3%BAsica/Tono%20nuevo.ogg"),
        Some(PathBuf::from("/home/example/Música/Tono nuevo.ogg"))
    );
    assert_eq!(
        file_uri_to_path("file://localhost/tmp/a.wav"),
        Some(PathBuf::from("/tmp/a.wav"))
    );
    assert_eq!(file_uri_to_path("https://coroom.example.com/a.wav"), None);
    assert_eq!(file_uri_to_path("file://otro/a.wav"), None);
    assert_eq!(file_uri_to_path("file:///a%2"), None, "incomplete escape");
}

#[test]
fn tones_are_checked_before_being_kept() {
    let dir = tempfile::tempdir().expect("directory");
    let wav = dir.path().join("tone.wav");
    std::fs::write(&wav, Builtin::Chime.wav()).expect("write");
    assert_eq!(check_tone(&wav), Ok(()));
    assert!(check_tone(&dir.path().join("missing.wav")).is_err());
    assert!(check_tone(dir.path()).is_err(), "a directory is not valid");
    let broken = dir.path().join("broken.wav");
    std::fs::write(&broken, b"RIFF....WAVE").expect("write");
    assert!(
        check_tone(&broken).is_err(),
        "an unreadable WAV is not valid"
    );
    let ogg = dir.path().join("tone.ogg");
    std::fs::write(&ogg, b"OggS").expect("write");
    assert_eq!(
        check_tone(&ogg).is_ok(),
        !cfg!(target_os = "windows"),
        "on Windows only WAV"
    );
}

#[test]
fn custom_files_are_checked_before_being_read() {
    let dir = tempfile::tempdir().expect("directory");
    let wav = dir.path().join("tone.wav");
    std::fs::write(&wav, Builtin::Chime.wav()).expect("write");
    assert!(read_wav(&wav).is_ok());

    let huge_ogg = dir.path().join("huge.ogg");
    std::fs::write(&huge_ogg, b"OggS\0\x02\0\0\0\0\0\0").expect("write");
    std::fs::File::options()
        .write(true)
        .open(&huge_ogg)
        .and_then(|file| file.set_len(MAX_WAV_BYTES * 4))
        .expect("grow");
    assert_eq!(read_wav(&huge_ogg), Err(WavError::NotWav), "another format");

    let huge_wav = dir.path().join("huge.wav");
    std::fs::write(&huge_wav, b"RIFF\xff\xff\xff\xffWAVE").expect("write");
    std::fs::File::options()
        .write(true)
        .open(&huge_wav)
        .and_then(|file| file.set_len(MAX_WAV_BYTES + 1))
        .expect("grow");
    assert_eq!(read_wav(&huge_wav), Err(WavError::TooLarge));
    let error = check_tone(&huge_wav).expect_err("too large");
    assert!(error.contains("16 MiB"), "{error}");

    let short = dir.path().join("short.wav");
    std::fs::write(&short, b"RIFF").expect("write");
    assert_eq!(read_wav(&short), Err(WavError::NotWav));
    assert!(matches!(
        read_wav(&dir.path().join("missing.wav")),
        Err(WavError::Unreadable(_))
    ));
    assert!(matches!(read_wav(dir.path()), Err(WavError::Unreadable(_))));
}

#[test]
fn picked_files_are_checked_in_the_picker_task() {
    assert_eq!(checked(Ok(None)), Ok(None));
    let error = checked(Err("no portal".into())).expect_err("failed");
    assert!(
        !error.contains("no portal"),
        "the raw error stays in the log: {error}"
    );
    assert!(
        error.contains(&crate::logging::log_path().display().to_string()),
        "{error}"
    );
    let dir = tempfile::tempdir().expect("directory");
    assert!(checked(Ok(Some(dir.path().join("missing.wav")))).is_err());
    let wav = dir.path().join("tone.wav");
    std::fs::write(&wav, Builtin::Chime.wav()).expect("write");
    assert_eq!(checked(Ok(Some(wav.clone()))), Ok(Some(wav)));
}

#[test]
fn wavs_of_every_common_format_are_read() {
    let samples = [0i16, 16_384, -16_384, 32_767];
    let pcm16 = tones::wav_pcm16(44_100, 2, &samples);
    let wav = decode_wav(&pcm16).expect("PCM 16");
    assert_eq!((wav.rate, wav.channels), (44_100, 2));
    assert_eq!(wav.samples, [0.0, 0.5, -0.5, 32_767.0 / 32_768.0]);

    let mut extensible = Vec::new();
    let data: Vec<u8> = [0i32, 4_194_304, -4_194_304]
        .iter()
        .flat_map(|s| s.to_le_bytes()[..3].to_vec())
        .collect();
    extensible.extend_from_slice(b"RIFF\0\0\0\0WAVE");
    extensible.extend_from_slice(b"LIST\x03\0\0\0abc\0");
    extensible.extend_from_slice(b"fmt \x28\0\0\0");
    extensible.extend_from_slice(&0xFFFEu16.to_le_bytes());
    extensible.extend_from_slice(&1u16.to_le_bytes());
    extensible.extend_from_slice(&96_000u32.to_le_bytes());
    extensible.extend_from_slice(&(96_000u32 * 3).to_le_bytes());
    extensible.extend_from_slice(&3u16.to_le_bytes());
    extensible.extend_from_slice(&24u16.to_le_bytes());
    extensible.extend_from_slice(&22u16.to_le_bytes());
    extensible.extend_from_slice(&24u16.to_le_bytes());
    extensible.extend_from_slice(&4u32.to_le_bytes());
    extensible.extend_from_slice(&1u16.to_le_bytes());
    extensible.extend_from_slice(&[0; 14]);
    extensible.extend_from_slice(b"data");
    extensible.extend_from_slice(&(data.len() as u32).to_le_bytes());
    extensible.extend_from_slice(&data);
    let wav = decode_wav(&extensible).expect("PCM 24 extensible");
    assert_eq!((wav.rate, wav.channels), (96_000, 1));
    assert_eq!(wav.samples, [0.0, 0.5, -0.5]);

    assert!(decode_wav(b"OggS").is_err());
    let mut adpcm = pcm16.clone();
    adpcm[20] = 2;
    assert!(decode_wav(&adpcm).is_err());
}

#[test]
fn custom_tones_are_resampled_and_capped() {
    let mono = Wav {
        rate: 24_000,
        channels: 1,
        samples: vec![0.5; 24_000],
    };
    let out = mono.to_stereo_48k(MAX_CUSTOM);
    assert_eq!(out.len(), 48_000 * 2, "one second, in stereo");
    assert!(
        out.iter().all(|s| (*s - 0.5).abs() < 1e-6),
        "no fade if not cut"
    );

    let long = Wav {
        rate: 48_000,
        channels: 2,
        samples: vec![0.25; 48_000 * 2 * 10],
    };
    let out = long.to_stereo_48k(MAX_CUSTOM);
    assert_eq!(out.len(), 48_000 * 2 * 3, "at most three seconds");
    assert!(out[out.len() - 1].abs() < 0.01, "ends in a fade");
    assert_eq!(out[0], 0.25);
}

#[test]
fn playback_follows_the_settings() {
    let mut settings = Settings::default();
    settings.audio.speaker = Some("usb-headset".to_owned());
    let joined = playback(&settings, SoundEvent::MemberJoined).expect("plays");
    assert_eq!(joined.source, Source::Tone(Builtin::Rise));
    assert_eq!(
        joined.device.as_deref(),
        Some("usb-headset"),
        "the chosen output"
    );
    assert_eq!(joined.gain, settings.notifications.gain());

    settings.notifications.chat_message = EventSound {
        tone: SoundChoice::File,
        file: Some(PathBuf::from("/home/example/tone.ogg")),
    };
    let chat = playback(&settings, SoundEvent::ChatMessage).expect("plays");
    assert_eq!(
        chat.source,
        Source::File(PathBuf::from("/home/example/tone.ogg"))
    );
    assert_eq!(chat.fallback, Builtin::Chime);

    settings.notifications.member_left.tone = SoundChoice::Off;
    assert_eq!(playback(&settings, SoundEvent::MemberLeft), None);
    settings.notifications.volume = 0;
    assert_eq!(playback(&settings, SoundEvent::MemberJoined), None);
}
