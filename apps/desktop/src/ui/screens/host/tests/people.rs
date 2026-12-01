use super::*;

fn is_open(app: &App, person: Person) -> bool {
    app.host
        .motion
        .people
        .get(&person)
        .is_some_and(Fold::is_open)
}

#[test]
fn a_person_opens_only_when_the_user_asks() {
    let mut app = app();
    app.screen = Screen::Main;
    open_room(&mut app);
    let people = [
        Person::Me,
        Person::Guest(GuestId(1)),
        Person::Guest(GuestId(2)),
    ];
    let changed = |talkers: Vec<u32>| {
        let mut bea = status(1, "Bea");
        bea.rtt_ms = Some(48.0);
        bea.permissions = Permissions {
            keyboard_mouse: true,
            gamepad_slot: Some(1),
            voice: true,
            gamepad_raw: true,
        };
        bea.gamepad = Some(coroom_session::remote::GuestPad {
            name: "Mando de ejemplo".into(),
            vendor: 0x1234,
            product: 0x5678,
            transport: coroom_session::remote::PadTransport::Hid,
            raw: true,
            note: Some(coroom_session::input::gamepad::PadNote::NotAGamepad),
        });
        Message::Event(Event::HostGuests(
            vec![bea, status(2, "Carla")],
            HostVoice {
                enabled: true,
                mic_muted: false,
                talkers,
            },
        ))
    };
    app.update(changed(vec![1, 2]));
    app.update(Message::Host(Msg::Keyboard(GuestId(2), true)));
    assert!(
        people.iter().all(|person| !is_open(&app, *person)),
        "cerrados"
    );

    app.update(Message::Host(Msg::Expand(Person::Guest(GuestId(1)))));
    assert!(is_open(&app, Person::Guest(GuestId(1))));
    app.update(changed(Vec::new()));
    app.now += Duration::from_secs(5);
    app.update(Message::Tick);
    assert!(is_open(&app, Person::Guest(GuestId(1))), "sigue abierto");
    assert!(!is_open(&app, Person::Me) && !is_open(&app, Person::Guest(GuestId(2))));

    app.update(Message::Host(Msg::Expand(Person::Me)));
    app.update(Message::Host(Msg::Expand(Person::Guest(GuestId(1)))));
    assert!(is_open(&app, Person::Me));
    assert!(
        !is_open(&app, Person::Guest(GuestId(1))),
        "cerrado por el usuario"
    );
    let fold = app.host.motion.people[&Person::Me].clone();
    assert!(fold.shown(app.now) < 1.0);
    assert!(animating(&app));
    app.now += app.motion().duration(Token::Panel);
    assert!((fold.shown(app.now) - 1.0).abs() < f32::EPSILON);
}
