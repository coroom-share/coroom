use super::*;

#[test]
fn with_the_room_open_the_source_and_audio_change_live() {
    let mut app = app();
    app.screen = crate::ui::app::Screen::Main;
    app.update(Message::Host(Msg::Mode(ShareMode::Window)));
    let game = window(1, "Juego", Some("juego.exe"));
    let other = window(2, "Otro juego", Some("otro.exe"));
    app.update(Message::Event(Event::ShareOptions(ShareOptions {
        source: SourceChoice::App,
        targets: vec![game.clone(), other.clone()],
        targets_error: None,
        apps: Ok(playing(&["juego.exe", "otro.exe", "discord.exe"])),
    })));
    open_room(&mut app);
    assert!(!app.host.source_changed());

    let effects = app.update(Message::Host(Msg::AppAudio(
        "discord.exe".into(),
        "discord".into(),
        false,
    )));
    assert_eq!(
        effects,
        [Effect::SetAppAudio(GameCapture::Apps(
            AppFilter::AllExcept(vec!["discord.exe".into()])
        ))]
    );
    assert_eq!(app.flush_settings(), Some(Effect::SaveSettings));

    app.update(Message::Host(Msg::ChangeSource(true)));
    assert!(app.host.changing_source);
    assert!(
        app.update(Message::Host(Msg::Target(TargetOption(other.clone()))))
            .is_empty()
    );
    assert!(app.host.source_changed());
    let effects = app.update(Message::Host(Msg::ApplySource));
    let [Effect::SwitchSource(request)] = effects.as_slice() else {
        panic!("{effects:?}");
    };
    assert_eq!(request.share.target, Some(other.clone()));
    assert_eq!(
        request.audio,
        GameCapture::Apps(AppFilter::AllExcept(vec!["discord.exe".into()])),
        "el audio va con la ventana nueva"
    );
    assert!(
        app.update(Message::Host(Msg::ApplySource)).is_empty(),
        "una vez cada vez"
    );
    app.update(Message::Event(Event::SourceSwitched(Ok(()))));
    assert!(!app.host.source_changed());
    assert!(!app.host.changing_source, "el selector se pliega");
    assert_eq!(
        app.host.shared.as_ref().and_then(|s| s.target.clone()),
        Some(other.clone())
    );

    app.update(Message::Host(Msg::ChangeSource(true)));
    app.update(Message::Host(Msg::Target(TargetOption(game))));
    app.update(Message::Host(Msg::ApplySource));
    app.update(Message::Event(Event::SourceSwitched(Err("no".into()))));
    assert!(app.host.switching.is_none());
    assert!(
        app.host.source_changed(),
        "lo elegido sigue sin transmitirse"
    );
    app.update(Message::Host(Msg::ChangeSource(false)));
    assert!(!app.host.source_changed());
    assert_eq!(app.host.target, Some(other));
}

#[test]
fn en_vivo_shows_its_time() {
    let mut app = app();
    app.screen = Screen::Main;
    open_room(&mut app);
    assert_eq!(live_label(&app).as_deref(), Some("Live 0:00"));
    let since = app.host.motion.live_since.expect("en vivo");
    app.now = since + Duration::from_millis(12 * 60_000 + 4_300);
    assert_eq!(live_label(&app).as_deref(), Some("Live 12:04"));
    settle(&mut app);
    assert_eq!(
        next_tick(&app),
        Some(since + Duration::from_secs(12 * 60 + 5)),
        "el segundo siguiente"
    );
    assert!(!animating(&app), "nada de continuo: un cuadro por segundo");
    app.now = since + Duration::from_secs(3_600 + 2 * 60 + 3);
    assert_eq!(live_label(&app).as_deref(), Some("Live 1:02:03"));
    app.page = Page::Home;
    assert_eq!(next_tick(&app), None, "sin la sala delante, nada");
    app.page = Page::Host;

    app.update(Message::Host(Msg::StopSharing));
    app.update(Message::Event(Event::SourceSwitched(Ok(()))));
    assert_eq!(live_label(&app), None, "solo voz");
    assert!(app.host.motion.live_ended.is_some(), "el rojo se apaga");
    assert!(animating(&app));
    app.now += app.motion().duration(Token::Screen);
    assert!(!animating(&app));
}

#[test]
fn the_copied_mark_goes_back() {
    let mut app = app();
    app.screen = Screen::Main;
    open_room(&mut app);
    settle(&mut app);
    app.host.motion.live_since = None;
    app.update(Message::Host(Msg::CopyCode));
    let at = app.host.motion.copied_at.expect("copiado");
    assert_eq!(next_tick(&app), Some(at + COPIED));
    app.now = at + COPIED;
    app.update(Message::Tick);
    assert_eq!(app.host.motion.copied_at, None);
    assert_eq!(next_tick(&app), None);
}
