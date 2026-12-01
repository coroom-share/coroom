use super::*;

#[test]
fn handing_the_room_over_is_silent_for_the_old_host() {
    let mut app = hosting();
    event(&mut app, guest_joined(1, "Bea"));
    event(&mut app, guest_joined(2, "Carla"));
    later(&mut app);
    app.host.handoff = Some((GuestId(1), "Bea".into()));
    app.update(Message::Event(Event::Host(SessionEvent::HandoffReply {
        guest: GuestId(1),
        code: Some("NEWRM2".into()),
    })));
    assert!(app.host.handing_over);
    assert!(
        event(&mut app, guest_left(1)).is_empty(),
        "Bea goes to her own"
    );
    later(&mut app);
    app.update(Message::Event(Event::HandedOver(Ok("NEWRM2".into()))));
    assert!(app.host.moving_to.is_some() && app.host.stopping);
    assert!(event(&mut app, guest_left(2)).is_empty(), "Carla too");
    later(&mut app);
    assert!(event(&mut app, Event::HostEnded(None)).is_empty());
    assert!(app.guest.is_some(), "joins Bea's as a guest");
    app.update(Message::Event(Event::GuestStarted(Ok(
        VideoFeed::detached(),
    ))));
    assert!(event(&mut app, members_of(&[(0, 11, "Bea"), (1, 30, "Ana")])).is_empty());
    later(&mut app);
    assert!(
        event(
            &mut app,
            members_of(&[(0, 11, "Bea"), (1, 30, "Ana"), (2, 12, "Carla")])
        )
        .is_empty(),
        "Carla comes from the previous room"
    );
    later(&mut app);
    assert_eq!(
        event(
            &mut app,
            members_of(&[
                (0, 11, "Bea"),
                (1, 30, "Ana"),
                (2, 12, "Carla"),
                (3, 13, "Dani")
            ])
        ),
        [SoundEvent::MemberJoined],
        "not Dani"
    );
    later(&mut app);
    event(
        &mut app,
        members_of(&[(0, 11, "Bea"), (1, 30, "Ana"), (3, 13, "Dani")]),
    );
    later(&mut app);
    assert_eq!(
        event(
            &mut app,
            members_of(&[
                (0, 11, "Bea"),
                (1, 30, "Ana"),
                (3, 13, "Dani"),
                (4, 12, "Carla")
            ])
        ),
        [SoundEvent::MemberJoined],
        "Carla comes back: now it counts as an arrival"
    );

    let mut app = hosting();
    event(&mut app, guest_joined(1, "Bea"));
    later(&mut app);
    app.update(Message::Host(host::Msg::Stop));
    app.update(Message::ConfirmDialog);
    assert!(app.host.stopping);
    assert!(event(&mut app, guest_left(1)).is_empty());
}

#[test]
fn moving_with_the_room_is_silent_for_the_other_guests() {
    let mut app = watching();
    let old_room = [
        (0, 10, "Bea"),
        (1, 20, "Ana"),
        (2, 12, "Carla"),
        (3, 13, "Dani"),
    ];
    event(&mut app, members_of(&old_room));
    later(&mut app);
    assert!(
        event(
            &mut app,
            Event::Guest(SessionEvent::MoveToRoom {
                code: "NEWRM2".into(),
                host_name: "Carla".into(),
            })
        )
        .is_empty()
    );
    later(&mut app);
    assert!(
        event(&mut app, members_of(&[(0, 10, "Bea"), (1, 20, "Ana")])).is_empty(),
        "the others leave too"
    );
    later(&mut app);
    assert!(event(&mut app, Event::GuestEnded(None)).is_empty());
    app.update(Message::Event(Event::GuestStarted(Ok(
        VideoFeed::detached(),
    ))));
    assert!(event(&mut app, members_of(&[(0, 12, "Carla"), (1, 20, "Ana")])).is_empty());
    later(&mut app);
    assert!(
        event(
            &mut app,
            members_of(&[
                (0, 12, "Carla"),
                (1, 20, "Ana"),
                (2, 10, "Bea"),
                (3, 13, "Dani")
            ])
        )
        .is_empty(),
        "Bea and Dani come from the previous room"
    );
    later(&mut app);
    assert_eq!(
        event(
            &mut app,
            members_of(&[
                (0, 12, "Carla"),
                (1, 20, "Ana"),
                (2, 10, "Bea"),
                (3, 13, "Dani"),
                (4, 40, "Eva")
            ])
        ),
        [SoundEvent::MemberJoined]
    );

    later(&mut app);
    event(&mut app, members_of(&[(0, 12, "Carla"), (1, 20, "Ana")]));
    guest::leave(&mut app);
    event(&mut app, Event::GuestEnded(None));
    assert!(app.notify.handed_over.is_empty());
}
