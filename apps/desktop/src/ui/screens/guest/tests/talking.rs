use super::*;

#[test]
fn whoever_starts_talking_goes_last_and_the_rest_keep_their_place() {
    assert_eq!(talk_order(&[], &[]), Vec::<u32>::new());
    assert_eq!(
        talk_order(&[], &[0, 2]),
        [0, 2],
        "a la vez, en el orden de la sala"
    );
    assert_eq!(
        talk_order(&[2], &[0, 2]),
        [2, 0],
        "quien ya hablaba sigue delante"
    );
    assert_eq!(talk_order(&[2, 0], &[0, 3]), [0, 3], "quien calla sale");
    assert_eq!(talk_order(&[3, 0], &[0, 2, 3]), [3, 0, 2]);
}

#[test]
fn the_talking_indicator_has_a_row_per_person_in_the_order_they_started() {
    let mut app = app();
    shots::video(&mut app);
    let member = |guest: u32, name: &str, you: bool| RoomMember {
        guest,
        leaf: guest,
        name: name.to_owned(),
        you,
        user: u64::from(guest) + 10,
        avatar: None,
    };
    app.update(Message::Event(Event::Guest(SessionEvent::Members(vec![
        member(0, "Bea", false),
        member(1, "Ana", true),
        member(2, "Carla", false),
        member(3, "Dani", false),
        member(4, "Eli", false),
        member(5, "Fran", false),
    ]))));
    let talk = |app: &mut App, who: &[&str]| {
        let mut stats = app
            .guest
            .as_ref()
            .and_then(|state| state.stats.clone())
            .expect("estadísticas");
        stats.summary.audio = Some(coroom_session::latency::AudioSummary {
            tracks: Vec::new(),
            av: None,
            speaking: who.iter().map(|name| (*name).to_owned()).collect(),
            status: String::new(),
        });
        stats.speaking = true;
        app.update(Message::Event(Event::GuestStats(Box::new(stats))));
        talking_names(app.guest.as_ref().expect("invitado"))
            .into_iter()
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    assert!(talk(&mut app, &[]).is_empty());
    assert_eq!(talk(&mut app, &["guest 3"]), ["Dani"]);
    assert_eq!(talk(&mut app, &["host", "guest 3"]), ["Dani", "Bea"]);
    assert_eq!(
        talk(&mut app, &["host", "guest 1", "guest 2", "guest 3"]),
        ["Dani", "Bea", "Carla"]
    );
    assert_eq!(talk(&mut app, &["host", "guest 2"]), ["Bea", "Carla"]);
    let state = app.guest.as_ref().expect("invitado");
    assert!(
        talking_view(&app, state, Motion::FULL).is_some(),
        "con gente hablando, se ve"
    );
    let five = talk(
        &mut app,
        &["host", "guest 2", "guest 3", "guest 4", "guest 5"],
    );
    assert_eq!(five, ["Bea", "Carla", "Dani", "Eli", "Fran"]);
    assert_eq!(
        coroom_ui::avatar::speaker_rows(five.len(), coroom_ui::avatar::SPEAKERS_MAX_ROWS),
        (3, 2),
        "tres filas y «y 2 más»"
    );
    assert_eq!(t!("room-speaking-more", n = 2), "and 2 more");
    assert!(talk(&mut app, &[]).is_empty());
    let state = app.guest.as_ref().expect("invitado");
    assert!(
        talking_view(&app, state, Motion::FULL).is_none(),
        "nadie habla: no se ve"
    );
}

#[test]
fn the_seat_row_only_shows_who_is_known_and_says_your_link_in_words() {
    let mut app = app();
    shots::joined(&mut app, false, false);
    let seats = |app: &App, with_you: bool| -> Vec<String> {
        let state = app.guest.as_ref().expect("invitado");
        let seats = room_seats(app, state, with_you);
        assert!(
            seats.iter().all(|person| person.lamp.is_none()),
            "sin lámparas de enlace"
        );
        seats.iter().map(|person| person.name.to_owned()).collect()
    };
    let you = app.account.as_ref().expect("cuenta").display_name.clone();
    assert_eq!(seats(&app, true), ["Bea".to_owned(), you]);
    assert_eq!(
        seats(&app, false),
        ["Bea"],
        "la sala de espera te pinta aparte"
    );
    app.guest.as_mut().expect("invitado").path = None;
    assert_eq!(seats(&app, true), ["Bea"], "sin conexión, sin butaca");
    let member = |guest: u32, name: &str, you: bool| RoomMember {
        guest,
        leaf: guest,
        name: name.to_owned(),
        you,
        user: u64::from(guest) + 10,
        avatar: None,
    };
    app.update(Message::Event(Event::Guest(SessionEvent::Members(vec![
        member(2, "Carla", false),
        member(1, "Ana", true),
        member(0, "Bea", false),
    ]))));
    assert_eq!(seats(&app, true), ["Bea", "Carla"]);
    app.update(Message::Event(Event::Guest(SessionEvent::Connected {
        path: Path::Relayed,
        remote: "192.0.2.10:4433".parse().expect("dirección"),
    })));
    assert_eq!(seats(&app, true), ["Bea", "Ana", "Carla"]);
    assert_eq!(seats(&app, false), ["Bea", "Carla"]);
    let state = app.guest.as_ref().expect("invitado");
    assert_eq!(
        room_summary(state),
        "3 in the room · your connection goes through the server (relay)"
    );
    app.update(Message::Event(Event::Guest(SessionEvent::Reconnecting {
        attempt: 1,
        of: 5,
        retry_in: Duration::from_secs(3),
        reason: "la red dejó de responder".to_owned(),
    })));
    let state = app.guest.as_ref().expect("invitado");
    assert_eq!(
        room_summary(state),
        "3 in the room · reconnecting to the host"
    );
    app.update(Message::Event(Event::Guest(SessionEvent::Reconnected {
        path: Path::Direct,
    })));
    let state = app.guest.as_ref().expect("invitado");
    assert_eq!(
        room_summary(state),
        "3 in the room · your connection is direct"
    );
    assert_eq!(named_row_width(0, 1000.0), 0.0);
    assert_eq!(named_row_width(1, 1000.0), seat::LABEL);
    assert_eq!(
        named_row_width(3, 1000.0),
        3.0 * seat::LABEL + 2.0 * space::XS
    );
    assert_eq!(named_row_width(6, 300.0), 300.0);
    assert_eq!(named_seats(coroom_ui::style::Surface::Window).min, 0);
}
