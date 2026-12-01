use super::*;

#[test]
fn the_game_audio_option_parses() {
    let parse = |values: &[&str]| {
        parse_game_capture(&values.iter().map(|v| (*v).to_owned()).collect::<Vec<_>>())
    };
    assert_eq!(parse(&["none"]), Ok(GameCapture::None));
    assert_eq!(parse(&["system"]), Ok(GameCapture::System));
    assert_eq!(parse(&["app", "Game"]), Ok(GameCapture::App("Game".into())));
    assert_eq!(parse(&["process", "4242"]), Ok(GameCapture::Process(4242)));
    assert!(parse(&["process", "four"]).is_err_and(|err| err.contains("PID")));
    assert!(parse(&["app"]).is_err_and(|err| err.contains("NAME")));
    assert!(parse(&["everything"]).is_err_and(|err| err.contains("none, system")));
    assert_eq!(
        parse(&["apps-except", "discord.exe, steam.exe"]),
        Ok(GameCapture::Apps(AppFilter::AllExcept(vec![
            "discord.exe".into(),
            "steam.exe".into()
        ])))
    );
    assert_eq!(
        parse(&["apps-except"]),
        Ok(GameCapture::Apps(AppFilter::AllExcept(Vec::new())))
    );
    assert_eq!(
        parse(&["apps-only", "game"]),
        Ok(GameCapture::Apps(AppFilter::Only(vec!["game".into()])))
    );
    assert!(parse(&["system", "extra"]).is_err());
}

#[test]
fn headless_audio_is_synthetic() {
    let host = host_audio(
        &HostAudioOptions {
            voice: true,
            ..HostAudioOptions::default()
        },
        true,
    );
    assert!(host.game.is_some() && host.voice.is_some() && host.speaker.is_some());
    let quiet = host_audio(
        &HostAudioOptions {
            game: GameCapture::None,
            ..HostAudioOptions::default()
        },
        true,
    );
    assert!(quiet.game.is_none() && quiet.voice.is_none());
    let guest = guest_audio(
        &JoinAudioOptions {
            voice: true,
            ptt: Some("F12".into()),
            ..JoinAudioOptions::default()
        },
        true,
    )
    .expect("audio");
    assert!(guest.speaker.is_some());
    assert_eq!(
        guest.voice.as_ref().map(|v| v.talk),
        Some(TalkMode::PushToTalk)
    );
    assert!(
        guest_audio(
            &JoinAudioOptions {
                disabled: true,
                ..JoinAudioOptions::default()
            },
            true
        )
        .is_none()
    );
}

#[test]
fn auto_allow_reads_kbm_and_pad() {
    assert_eq!(
        AutoAllow::parse("kbm,pad"),
        Ok(AutoAllow {
            keyboard_mouse: true,
            gamepad: true
        })
    );
    assert_eq!(
        AutoAllow::parse("pad"),
        Ok(AutoAllow {
            keyboard_mouse: false,
            gamepad: true
        })
    );
    assert!(AutoAllow::parse("").is_ok_and(|auto| auto.is_empty()));
    assert!(AutoAllow::parse("kbm,mouse").is_err());
}

#[test]
fn the_data_directory_is_named_coroom() {
    assert!(default_data_dir().ends_with("coroom") || default_data_dir().ends_with("coroom-data"));
}
