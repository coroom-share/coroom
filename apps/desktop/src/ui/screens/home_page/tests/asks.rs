use super::*;

#[test]
fn activity_updates_the_friend_and_counts_as_an_update() {
    let mut app = main_app();
    with_friends(&mut app);
    app.now += Duration::from_secs(3);
    app.update(Message::Event(Event::Activity {
        user: 3,
        activity: Activity::Playing,
    }));
    assert_eq!(app.home.friends_updated, Some(app.now));
    let carla = |app: &App| app.friends.loaded().unwrap().friends[1].clone();
    assert_eq!(carla(&app).activity, Activity::Playing);
    app.update(Message::Event(Event::Presence {
        user: 3,
        online: false,
    }));
    assert!(!carla(&app).online);
    assert_eq!(carla(&app).activity, Activity::Idle, "offline: nothing");
}

#[test]
fn ask_to_join_needs_a_hosting_friend_and_no_room() {
    let mut app = main_app();
    with_friends(&mut app);
    assert!(app.update(Message::Home(Msg::AskToJoin(3))).is_empty());
    assert!(app.home.asked_at.is_empty());
    app.host.starting = true;
    assert!(app.update(Message::Home(Msg::AskToJoin(2))).is_empty());
    app.host.starting = false;
    let effects = app.update(Message::Home(Msg::AskToJoin(2)));
    assert_eq!(effects, [Effect::AskToJoin(2)]);
    assert_eq!(app.home.asked_at.get(&2), Some(&app.now));
    assert!(app.toasts.iter().any(|t| t.text.contains("Bea")));
    assert!(app.update(Message::Home(Msg::AskToJoin(2))).is_empty());
}

#[test]
fn a_pending_ask_expires() {
    let mut app = main_app();
    with_friends(&mut app);
    let start = app.now;
    app.update(Message::Home(Msg::AskToJoin(2)));
    app.toasts.clear();
    app.page = Page::Settings;
    assert_eq!(app.next_tick(), Some(start + JOIN_REQUEST_TTL));
    app.now = start + JOIN_REQUEST_TTL - Duration::from_secs(1);
    app.update(Message::Tick);
    assert!(app.home.asked_at.contains_key(&2), "still waiting");
    app.now = start + JOIN_REQUEST_TTL;
    app.update(Message::Tick);
    assert!(app.home.asked_at.is_empty());
    assert!(
        app.toasts
            .iter()
            .any(|t| t.text.contains("Bea") && t.text.contains("didn’t respond")),
        "{:?}",
        app.toasts
    );
    assert_eq!(next_tick(&app), None, "nothing left to wait for");
}

#[test]
fn an_invitation_from_the_asked_host_joins_at_once() {
    let mut app = main_app();
    with_friends(&mut app);
    app.update(Message::Home(Msg::AskToJoin(2)));
    app.toasts.clear();
    invited(&mut app, 3, "CCCCCC");
    assert_eq!(app.invitations.len(), 1, "Carla was not the one asked");
    assert_eq!(app.screen, Screen::Main);
    let effects = app.update(Message::Event(Event::Invited(Invitation {
        from_user: 2,
        from_name: "Bea".into(),
        code: "K7Q2MZ".into(),
    })));
    assert!(
        effects.contains(&Effect::Join("K7Q2MZ".into())),
        "{effects:?}"
    );
    assert_eq!(app.screen, Screen::Guest);
    assert!(app.home.asked_at.is_empty());
    assert_eq!(app.invitations.len(), 1, "Carla's stays");
    assert!(
        app.toasts
            .iter()
            .any(|t| t.text.contains("Bea is letting you in")),
        "{:?}",
        app.toasts
    );
}

#[test]
fn a_decline_clears_the_pending_ask() {
    let mut app = main_app();
    with_friends(&mut app);
    app.update(Message::Home(Msg::AskToJoin(2)));
    app.toasts.clear();
    assert!(
        app.update(Message::Event(Event::JoinDeclined {
            from_user: 2,
            from_name: "Bea".into(),
        }))
        .is_empty()
    );
    assert!(app.home.asked_at.is_empty());
    assert!(
        app.toasts
            .iter()
            .any(|t| t.text.contains("Bea can’t let you in right now")),
        "{:?}",
        app.toasts
    );
    app.update(Message::Home(Msg::AskToJoin(2)));
    app.update(Message::Event(Event::Activity {
        user: 2,
        activity: Activity::Idle,
    }));
    assert!(app.home.asked_at.is_empty(), "the room closed");
    app.update(Message::Event(Event::Activity {
        user: 2,
        activity: Activity::Hosting,
    }));
    app.update(Message::Home(Msg::AskToJoin(2)));
    app.toasts.clear();
    app.update(Message::Event(Event::JoinRequestFailed {
        message: "your friend has no open room".into(),
    }));
    assert!(app.home.asked_at.is_empty());
    assert_eq!(app.toasts.len(), 1);
}
