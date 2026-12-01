use super::*;

#[test]
fn your_own_row_says_you_are_talking_from_the_local_audio() {
    let mut app = app();
    shots::video(&mut app);
    let members = vec![
        RoomMember {
            guest: 0,
            leaf: 0,
            name: "Bea".to_owned(),
            you: false,
            user: 1,
            avatar: None,
        },
        RoomMember {
            guest: 1,
            leaf: 1,
            name: "Ana".to_owned(),
            you: true,
            user: 2,
            avatar: None,
        },
    ];
    app.update(Message::Event(Event::Guest(SessionEvent::Members(
        members.clone(),
    ))));
    let state = app.guest.as_mut().expect("invitado");
    let stats = state.stats.as_mut().expect("estadísticas");
    stats.summary.audio = Some(coroom_session::latency::AudioSummary {
        tracks: Vec::new(),
        av: None,
        speaking: vec!["host".to_owned(), "guest 1".to_owned()],
        status: String::new(),
    });
    stats.speaking = false;
    let state = app.guest.as_ref().expect("invitado");
    assert!(
        member_talks(state, &members[0]),
        "el anfitrión, por VoiceState"
    );
    assert!(!member_talks(state, &members[1]));
    app.guest
        .as_mut()
        .and_then(|state| state.stats.as_mut())
        .expect("estadísticas")
        .speaking = true;
    let state = app.guest.as_ref().expect("invitado");
    assert!(member_talks(state, &members[1]), "uno mismo, por su audio");
}

#[test]
fn the_game_volume_is_applied_on_entering_and_remembered_on_release() {
    let mut app = app();
    app.settings.audio.game_volume = 60;
    start(&mut app, "K7Q2MZ".into());
    assert_eq!(
        app.guest.as_ref().expect("invitado").game_volume,
        DEFAULT_VOICE_VOLUME,
        "hasta que arranca la sesión, el normal"
    );
    let effects = app.update(Message::Event(Event::GuestStarted(Ok(
        VideoFeed::detached(),
    ))));
    assert_eq!(effects, [Effect::SetGameGain { gain: 0.6 }]);
    assert_eq!(app.guest.as_ref().expect("invitado").game_volume, 60);
    let effects = app.update(Message::Guest(Msg::GameVolume(150)));
    assert_eq!(effects, [Effect::SetGameGain { gain: 1.5 }]);
    assert_eq!(app.settings.audio.game_volume, 60, "aún no se soltó");
    assert!(app.update(Message::Guest(Msg::GameVolumeDone)).is_empty());
    assert_eq!(app.settings.audio.game_volume, 150);
    assert_eq!(app.flush_settings(), Some(Effect::SaveSettings));
    let effects = app.update(Message::Guest(Msg::GameVolume(250)));
    assert_eq!(effects, [Effect::SetGameGain { gain: 2.0 }]);
    assert_eq!(app.guest.as_ref().expect("invitado").game_volume, 200);
    app.settings.audio.game_volume = DEFAULT_VOICE_VOLUME;
    assert!(
        app.update(Message::Event(Event::GuestStarted(Ok(
            VideoFeed::detached()
        ))))
        .is_empty()
    );
    assert_eq!(
        app.guest.as_ref().expect("invitado").game_volume,
        DEFAULT_VOICE_VOLUME
    );
    assert!(app.guest.as_ref().expect("invitado").volumes.is_empty());
}
