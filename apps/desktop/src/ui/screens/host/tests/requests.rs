use super::*;

#[test]
fn join_requests_are_listed_and_answered() {
    let mut app = app();
    app.screen = Screen::Main;
    app.update(Message::Event(Event::Friends(Ok(Friends {
        friends: vec![friend(4, "Dani", true), friend(5, "Eli", true)],
        incoming: Vec::new(),
        outgoing: Vec::new(),
    }))));
    app.update(Message::Event(Event::JoinRequested {
        from_user: 4,
        from_name: "Dani".into(),
    }));
    assert!(app.host.join_requests.is_empty());
    assert!(
        app.toasts
            .iter()
            .any(|t| t.text.contains("Dani wants to join"))
    );
    app.toasts.clear();
    open_room(&mut app);
    assert_eq!(app.page, Page::Host);
    app.toasts.clear();
    app.update(Message::Event(Event::JoinRequested {
        from_user: 4,
        from_name: "Dani".into(),
    }));
    assert_eq!(app.host.join_requests.len(), 1);
    assert!(app.toasts.is_empty(), "a la vista: sin aviso");
    app.page = Page::Home;
    app.now += Duration::from_secs(5);
    app.update(Message::Event(Event::JoinRequested {
        from_user: 4,
        from_name: "Dani".into(),
    }));
    app.update(Message::Event(Event::JoinRequested {
        from_user: 5,
        from_name: "Eli".into(),
    }));
    assert_eq!(app.host.join_requests.len(), 2);
    assert_eq!(app.host.join_requests[0].at, app.now);
    assert!(
        app.toasts
            .iter()
            .any(|t| t.text.contains("Dani wants to join"))
    );
    app.toasts.clear();
    let effects = app.update(Message::Host(Msg::AllowJoin(4)));
    assert_eq!(effects, [Effect::Invite(4)]);
    assert!(app.toasts.iter().any(|t| t.text.contains("Dani")));
    assert_eq!(app.host.join_requests.len(), 1);
    assert_eq!(
        app.update(Message::Host(Msg::DeclineJoin(5))),
        [Effect::DeclineJoin(5)]
    );
    assert!(app.host.join_requests.is_empty());
    assert!(app.update(Message::Host(Msg::AllowJoin(4))).is_empty());
    assert!(app.update(Message::Host(Msg::DeclineJoin(5))).is_empty());
}

#[test]
fn join_requests_expire_or_end_when_the_guest_joins() {
    let mut app = app();
    app.screen = Screen::Main;
    open_room(&mut app);
    let start = app.now;
    app.update(Message::Event(Event::JoinRequested {
        from_user: 13,
        from_name: "Dani".into(),
    }));
    assert_eq!(next_tick(&app), Some(start + Duration::from_secs(1)));
    app.now += Duration::from_millis(2_300);
    assert_eq!(next_tick(&app), Some(start + Duration::from_secs(3)));
    app.page = Page::Home;
    assert_eq!(next_tick(&app), Some(start + JOIN_REQUEST_TTL));
    app.now = start + JOIN_REQUEST_TTL - Duration::from_secs(1);
    app.update(Message::Tick);
    assert_eq!(app.host.join_requests.len(), 1, "todavía");
    app.now = start + JOIN_REQUEST_TTL;
    app.update(Message::Tick);
    assert!(app.host.join_requests.is_empty(), "caducó");
    assert_eq!(app.host.motion.requests_leaving.len(), 1, "plegándose");
    let exit = app.motion().exit_duration(Token::Panel);
    assert_eq!(next_tick(&app), Some(app.now + exit));
    app.now += exit;
    app.update(Message::Tick);
    assert!(app.host.motion.requests_leaving.is_empty(), "plegada");
    assert_eq!(next_tick(&app), None);
    app.update(Message::Event(Event::JoinRequested {
        from_user: 13,
        from_name: "Dani".into(),
    }));
    app.update(Message::Event(Event::Host(SessionEvent::GuestJoined {
        guest: GuestId(3),
        user: 13,
        name: "Dani".into(),
        fingerprint: "ef".repeat(32),
        safety_number: coroom_transport::crypto::SafetyNumber::between(&[1; 32], &[3; 32]),
        permissions: Permissions::VIEW_ONLY,
    })));
    assert!(app.host.join_requests.is_empty());
    app.update(Message::Event(Event::JoinRequested {
        from_user: 14,
        from_name: "Eli".into(),
    }));
    app.update(Message::Event(Event::HostEnded(None)));
    assert!(app.host.join_requests.is_empty());
}

#[test]
fn marked_friends_are_invited_once_the_room_exists() {
    let mut app = app();
    app.update(Message::Event(Event::Friends(Ok(Friends {
        friends: vec![
            friend(2, "Bea", true),
            friend(3, "Carla", true),
            friend(4, "Dani", false),
        ],
        incoming: Vec::new(),
        outgoing: Vec::new(),
    }))));
    assert_eq!(app.host.friends_at, Some(app.now), "en vivo · hace 0 s");
    app.update(Message::Host(Msg::Mark(2, true)));
    app.update(Message::Host(Msg::Mark(3, true)));
    app.update(Message::Host(Msg::Mark(3, false)));
    app.update(Message::Host(Msg::Mark(4, true)));
    assert_eq!(marked_count(&app), 1, "Dani está desconectado");
    let effects = app.update(Message::Host(Msg::Start));
    assert!(!effects.contains(&Effect::Invite(2)), "aún sin sala");
    app.update(Message::Event(Event::HostStarted(
        Ok(VideoFeed::detached()),
    )));
    let effects = app.update(Message::Event(Event::Host(SessionEvent::RoomCreated {
        code: "K7Q2MZ".into(),
        fingerprint: "cd".repeat(32),
    })));
    assert_eq!(effects, [Effect::Invite(2)]);
    assert!(app.toasts.iter().any(|t| t.text.contains("Bea")));
    assert!(app.host.invite.is_empty(), "una sola vez");
}

#[test]
fn let_in_is_primary_only_when_nothing_else_is() {
    let mut app = app();
    open_room(&mut app);
    assert_eq!(view::request_kind(&app.host), Kind::Primary);
    app.host.changing_source = true;
    assert_eq!(view::request_kind(&app.host), Kind::Normal);
}
