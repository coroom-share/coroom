use super::*;

#[test]
fn connecting_shows_the_steps_and_waits_for_the_estimate() {
    let mut app = app();
    app.screen = crate::ui::app::Screen::Main;
    let effects = start(&mut app, "K7Q2MZ".into());
    assert_eq!(effects, [Effect::StopLobby, Effect::Join("K7Q2MZ".into())]);
    let feed = VideoFeed::detached();
    app.update(Message::Event(Event::GuestStarted(Ok(Arc::clone(&feed)))));
    let joined = SessionEvent::Joined {
        host_name: "Ana".into(),
        host_fingerprint: "ab".repeat(32),
        safety_number: coroom_transport::crypto::SafetyNumber::between(&[1; 32], &[2; 32]),
    };
    assert_eq!(
        app.update(Message::Event(Event::Guest(joined))),
        [Effect::SaveSettings]
    );
    app.update(Message::Event(Event::Guest(SessionEvent::Connected {
        path: Path::Direct,
        remote: "192.0.2.10:4433".parse().expect("dirección"),
    })));
    app.update(Message::Event(Event::Guest(
        SessionEvent::QualityEstimate {
            rtt_ms: 12.0,
            level: QualityLevel::from_rtt_ms(12.0),
        },
    )));
    let state = app.guest.as_ref().expect("invitado");
    assert_eq!(state.host_name.as_deref(), Some("Ana"));
    assert_eq!(
        state.estimate.map(|e| e.level),
        Some(QualityLevel::Excellent)
    );
    feed.push(frame(), None, None);
    app.update(Message::Tick);
    assert_eq!(app.guest.as_ref().map(|g| g.phase), Some(Phase::Connecting));
    app.now += ESTIMATE_DWELL;
    app.update(Message::Tick);
    let state = app.guest.as_ref().expect("invitado");
    assert_eq!(state.phase, Phase::Video);
    assert!(state.bar_visible(app.now), "la barra se ve al empezar");
    assert!(state.animating(Motion::FULL), "y entra con su animación");
    app.now += motion::BAR_HIDE;
    app.update(Message::Tick);
    assert!(
        !app.guest.as_ref().is_some_and(|g| g.bar_visible(app.now)),
        "y se oculta sola"
    );
    assert_eq!(
        app.guest.as_ref().and_then(State::next_tick),
        None,
        "oculta, no hace falta despertar (nada de bucles)"
    );
    app.update(Message::PointerMoved);
    assert!(app.guest.as_ref().is_some_and(|g| g.bar_visible(app.now)));
}

#[test]
fn nothing_animates_while_connecting_and_the_next_tick_is_a_deadline() {
    let mut app = app();
    shots::joined(&mut app, true, false);
    let state = app.guest.as_ref().expect("invitado");
    assert_eq!(state.phase, Phase::Connecting);
    assert!(
        !state.animating(Motion::FULL),
        "los pasos no se animan a cada refresco"
    );
    assert_eq!(
        state.next_tick(),
        None,
        "sin vídeo no hay plazo que esperar"
    );
    let feed = Arc::clone(&state.feed);
    feed.push(frame(), None, None);
    let estimate_at = state.estimate.expect("estimación").at;
    assert_eq!(state.next_tick(), Some(estimate_at + ESTIMATE_DWELL));
    app.update(Message::Event(Event::Guest(SessionEvent::Reconnecting {
        attempt: 1,
        of: 3,
        retry_in: Duration::from_millis(2400),
        reason: "red".into(),
    })));
    let state = app.guest.as_ref().expect("invitado");
    assert!(!state.animating(Motion::FULL));
    let next = state.next_tick().expect("plazo");
    assert_eq!(next, app.now + Duration::from_millis(400));
}

#[test]
fn the_ring_spins_only_while_trying_paths() {
    let mut app = app();
    start(&mut app, "K7Q2MZ".into());
    app.update(Message::Event(Event::Guest(SessionEvent::Joined {
        host_name: "Bea".into(),
        host_fingerprint: "b7".repeat(32),
        safety_number: crate::ui::shots::safety(),
    })));
    let state = app.guest.as_ref().expect("invitado");
    assert!(!state.trying_paths(), "aún sin claves");
    app.update(Message::Event(Event::Guest(SessionEvent::EpochChanged {
        epoch: 1,
    })));
    let state = app.guest.as_ref().expect("invitado");
    assert!(state.trying_paths() && state.animating(Motion::FULL));
    assert!(!state.animating(Motion::OFF), "sin animaciones, quieto");
    app.update(Message::Event(Event::Guest(SessionEvent::Connected {
        path: Path::Relayed,
        remote: "192.0.2.10:4433".parse().expect("dirección"),
    })));
    let state = app.guest.as_ref().expect("invitado");
    assert!(!state.trying_paths() && !state.animating(Motion::FULL));
}

#[test]
fn reconnection_and_endings_are_explained() {
    let mut app = app();
    start(&mut app, "K7Q2MZ".into());
    app.update(Message::Event(Event::Guest(SessionEvent::Reconnecting {
        attempt: 2,
        of: 5,
        retry_in: Duration::from_secs(1),
        reason: "error de red".into(),
    })));
    assert!(app.guest.as_ref().is_some_and(|g| g.reconnecting.is_some()));
    assert_eq!(
        app.update(Message::Guest(Msg::Reconnect)),
        [Effect::Reconnect]
    );
    app.update(Message::Event(Event::Guest(SessionEvent::Reconnected {
        path: Path::Relayed,
    })));
    assert!(app.guest.as_ref().is_some_and(|g| g.reconnecting.is_none()));
    assert!(app.toasts.iter().any(|t| t.text.contains("restored")));
    app.update(Message::Event(Event::GuestEnded(Some(GuestEnd::from(
        SessionError::Removed,
    )))));
    assert!(matches!(
        &app.dialog,
        Some(Dialog::SessionEnded { title, .. }) if title.contains("removed you")
    ));
    app.update(Message::ConfirmDialog);
    assert!(app.guest.is_none());
    assert_eq!(app.screen, Screen::Login, "sin cuenta, al inicio de sesión");
}

#[test]
fn short_relay_reasons() {
    assert_eq!(
        short_relay_reason("only local network addresses and none answered"),
        "local network only"
    );
    assert_eq!(short_relay_reason("relay use was requested"), "forced");
    assert_eq!(
        short_relay_reason("3 of 4 addresses failed"),
        "direct failed"
    );
}
