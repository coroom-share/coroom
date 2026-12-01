use super::*;

#[test]
fn the_screen_does_not_lock_while_watching_a_stream() {
    let mut app = app();
    shots::joined(&mut app, false, true);
    app.update(Message::Event(Event::Guest(SessionEvent::Sharing(true))));
    app.now += ESTIMATE_DWELL;
    app.update(Message::Tick);
    assert!(app.video_in_front());
    assert!(app.wants_idle_inhibit());
    app.update(Message::Event(Event::Guest(SessionEvent::Sharing(false))));
    assert!(
        !app.wants_idle_inhibit(),
        "sin nada compartido no hay qué mirar"
    );
}

#[test]
fn the_pointer_hides_with_the_bar_in_fullscreen() {
    let mut app = watching();
    app.update(Message::PointerMoved);
    assert!(!app.hides_pointer(), "en ventana, no");
    app.update(Message::FullscreenChanged(true));
    app.update(Message::PointerMoved);
    assert!(!app.hides_pointer(), "recién movido, con la barra");
    app.now += motion::BAR_HIDE;
    app.update(Message::Tick);
    assert!(app.hides_pointer(), "quieto: se va con la barra");
    app.update(Message::PointerMoved);
    assert!(!app.hides_pointer(), "vuelve al moverlo");
    app.now += motion::BAR_HIDE;
    app.update(Message::Tick);
    app.update(Message::FullscreenChanged(false));
    assert!(!app.hides_pointer());
}

#[test]
fn only_a_fullscreen_voice_room_keeps_the_monitor_refresh() {
    let mut app = app();
    shots::joined(&mut app, false, true);
    app.update(Message::Event(Event::Guest(SessionEvent::Sharing(false))));
    app.update(Message::Tick);
    assert!(app.video_in_front());
    assert!(!app.keeps_refresh(), "en ventana, no");
    app.update(Message::FullscreenChanged(true));
    assert!(
        app.keeps_refresh(),
        "a pantalla completa sin nada compartido"
    );
    app.update(Message::Event(Event::Guest(SessionEvent::Sharing(true))));
    assert!(!app.keeps_refresh(), "con transmisión manda el vídeo");
    app.update(Message::Event(Event::Guest(SessionEvent::Sharing(false))));
    assert!(app.keeps_refresh());
    app.update(Message::FullscreenChanged(false));
    assert!(!app.keeps_refresh());
}

#[test]
fn quitting_inside_a_room_asks_first() {
    let mut app = app();
    shots::joined(&mut app, false, true);
    assert!(app.in_room_as_guest());
    let effects = app.update(Message::Shortcut(crate::ui::app::Shortcut::Quit));
    assert!(effects.is_empty(), "{effects:?}");
    assert!(matches!(
        app.dialog,
        Some(crate::ui::app::Dialog::QuitWhileGuest)
    ));
    let effects = app.update(Message::ConfirmDialog);
    assert!(
        effects.iter().any(|e| matches!(e, Effect::Leave)),
        "{effects:?}"
    );
    assert!(matches!(effects.last(), Some(Effect::Quit)), "{effects:?}");
}

#[test]
fn a_join_from_the_command_line_quits_when_the_session_ends() {
    let ends = [
        None,
        Some(crate::ui::app::GuestEnd {
            kind: EndKind::RoomClosed,
            text: "El anfitrión cerró la sala.".to_owned(),
        }),
    ];
    for end in ends {
        let mut app = watching();
        app.probe = true;
        let effects = app.update(Message::Event(Event::GuestEnded(end.clone())));
        assert!(effects.contains(&Effect::Quit), "{end:?}: {effects:?}");
        assert!(app.dialog.is_none(), "{end:?}: {:?}", app.dialog);
        assert!(app.guest.is_none(), "{end:?}");
    }
    let mut app = watching();
    app.probe = true;
    let effects = app.update(Message::Guest(Msg::Leave));
    assert_eq!(effects, vec![Effect::Quit]);
    assert!(app.dialog.is_none());
}

#[test]
fn home_does_not_join_another_room_from_inside_one() {
    let mut app = app();
    shots::video(&mut app);
    app.update(Message::Navigate(Page::Home));
    app.update(Message::Home(crate::ui::screens::home::Msg::Code(
        "ABCDEF".into(),
    )));
    let effects = app.update(Message::Home(crate::ui::screens::home::Msg::Join));
    assert!(effects.is_empty(), "{effects:?}");
    assert_eq!(app.guest.as_ref().map(|g| g.code.as_str()), Some("K7Q2MZ"));
}

#[test]
fn leaving_asks_and_permission_changes_are_announced() {
    let mut app = app();
    start(&mut app, "K7Q2MZ".into());
    app.update(Message::Guest(Msg::Leave));
    assert_eq!(app.dialog, Some(Dialog::Leave));
    assert_eq!(
        app.update(Message::ConfirmDialog),
        [Effect::SetImmersive(false), Effect::Leave]
    );
    assert!(
        app.update(Message::Guest(Msg::Cancel)).is_empty(),
        "ya saliendo"
    );
    let view_only = Allowed::default();
    let kbm = Allowed {
        keyboard_mouse: true,
        gamepad_slot: None,
    };
    assert!(permissions_notice(view_only, kbm).is_some_and(|(_, t)| t.contains("keyboard")));
    assert!(permissions_notice(kbm, view_only).is_some_and(|(tone, _)| tone == Tone::Warning));
    let pad = Allowed {
        keyboard_mouse: false,
        gamepad_slot: Some(2),
    };
    assert!(permissions_notice(view_only, pad).is_some_and(|(_, t)| t.contains("player 2")));
    assert_eq!(permissions_notice(kbm, kbm), None);
    app.update(Message::Event(Event::GuestEnded(None)));
    assert!(app.guest.is_none(), "salida normal: sin diálogo");
}
