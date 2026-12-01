use super::*;

#[test]
fn the_own_room_on_another_device_is_one_tap_away() {
    let mut app = app();
    app.update(Message::Event(Event::OwnRooms(vec![
        OwnRoom {
            code: "K7Q2MZ".into(),
            device: "Example computer".into(),
        },
        OwnRoom {
            code: "ABCDEF".into(),
            device: "Laptop".into(),
        },
    ])));
    let codes: Vec<&str> = own_rooms(&app)
        .iter()
        .map(|room| room.code.as_str())
        .collect();
    assert_eq!(codes, ["K7Q2MZ", "ABCDEF"]);
    let effects = app.update(Message::Home(Msg::Accept("K7Q2MZ".into())));
    assert!(
        effects.contains(&Effect::Join("K7Q2MZ".into())),
        "{effects:?}"
    );

    app.update(Message::Event(Event::OwnRooms(Vec::new())));
    assert!(
        own_rooms(&app).is_empty(),
        "closed on the other one, it goes away"
    );
}

#[test]
fn invitations_join_and_disappear() {
    let mut app = main_app();
    invited(&mut app, 3, "K7Q2MZ");
    assert_eq!(app.home.invited_at.get(&3), Some(&app.now));
    let effects = app.update(Message::Home(Msg::Accept("K7Q2MZ".into())));
    assert!(effects.contains(&Effect::Join("K7Q2MZ".into())));
    assert!(app.invitations.is_empty());
    assert!(app.home.invited_at.is_empty());
}

#[test]
fn ignoring_an_invitation_only_drops_it() {
    let mut app = main_app();
    invited(&mut app, 3, "K7Q2MZ");
    invited(&mut app, 4, "BBBBBB");
    assert!(app.update(Message::Home(Msg::Ignore(3))).is_empty());
    assert_eq!(app.invitations.len(), 1);
    assert_eq!(app.invitations[0].from_user, 4);
    assert!(!app.home.invited_at.contains_key(&3));
    assert_eq!(app.screen, Screen::Main);
}

#[test]
fn invitations_count_down_and_expire() {
    let mut app = main_app();
    let start = app.now;
    invited(&mut app, 3, "K7Q2MZ");
    app.toasts.clear();
    assert_eq!(app.next_tick(), Some(start + Duration::from_secs(1)));
    app.now = start + Duration::from_millis(8_400);
    assert_eq!(app.next_tick(), Some(start + Duration::from_secs(9)));
    app.update(Message::Tick);
    assert_eq!(app.invitations.len(), 1);
    app.page = Page::Settings;
    assert_eq!(app.next_tick(), Some(start + INVITATION_TTL));
    app.now = start + INVITATION_TTL;
    app.update(Message::Tick);
    assert!(app.invitations.is_empty(), "caducó");
    assert!(app.home.invited_at.is_empty());
    let exit = app.motion().exit_duration(Token::Panel);
    if exit.is_zero() {
        assert!(app.home.leaving.is_empty());
    } else {
        assert_eq!(app.home.leaving.len(), 1, "it is folding away");
        assert_eq!(app.next_tick(), Some(app.now + exit));
        app.now += exit;
        app.update(Message::Tick);
        assert!(app.home.leaving.is_empty());
    }
    assert_eq!(app.next_tick(), None);
}

#[test]
fn a_new_invitation_from_the_same_friend_restarts_the_count() {
    let mut app = main_app();
    let start = app.now;
    invited(&mut app, 3, "AAAAAA");
    app.now = start + Duration::from_secs(50);
    invited(&mut app, 3, "BBBBBB");
    app.now = start + Duration::from_secs(70);
    app.update(Message::Tick);
    assert_eq!(app.invitations.len(), 1);
    assert_eq!(app.invitations[0].code, "BBBBBB");
}

#[test]
fn friends_update_time_is_recorded_without_ticks() {
    let mut app = main_app();
    let start = app.now;
    app.update(Message::Event(Event::Friends(Ok(Friends {
        friends: vec![friend(2, "Bea", false)],
        incoming: Vec::new(),
        outgoing: Vec::new(),
    }))));
    assert_eq!(app.home.friends_updated, Some(start));
    assert_eq!(app.next_tick(), None);
    app.now = start + Duration::from_secs(90);
    assert_eq!(app.next_tick(), None);
    assert!(
        friends::updated(&app).is_some_and(|text| text.contains("updated")),
        "{:?}",
        friends::updated(&app)
    );
    app.update(Message::Event(Event::Presence {
        user: 2,
        online: true,
    }));
    assert_eq!(app.home.friends_updated, Some(app.now));
    assert!(app.friends.loaded().is_some_and(|f| f.friends[0].online));
    let summary = friends::summary(app.friends.loaded().unwrap());
    assert_eq!(summary, "1 online");
}
