use super::*;

#[test]
fn guests_hear_the_others_but_not_themselves() {
    let mut app = watching();
    assert!(event(&mut app, members(&[(0, "Bea"), (1, "Ana")])).is_empty());
    later(&mut app);
    assert_eq!(
        event(&mut app, members(&[(0, "Bea"), (1, "Ana"), (2, "Carla")])),
        [SoundEvent::MemberJoined]
    );
    later(&mut app);
    assert!(
        event(&mut app, members(&[(0, "Bea"), (1, "Ana"), (2, "Carla")])).is_empty(),
        "the same list again makes no sound"
    );
    assert_eq!(
        event(&mut app, members(&[(0, "Bea"), (1, "Ana")])),
        [SoundEvent::MemberLeft]
    );
    later(&mut app);
    assert_eq!(
        event(&mut app, Event::GuestEnded(None)),
        [SoundEvent::MemberLeft],
        "the host closed the room"
    );

    let mut app = watching();
    event(&mut app, members(&[(0, "Bea"), (1, "Ana")]));
    guest::leave(&mut app);
    later(&mut app);
    assert!(
        event(&mut app, Event::GuestEnded(None)).is_empty(),
        "leaving oneself"
    );
    let mut app = watching();
    event(&mut app, members(&[(0, "Bea"), (1, "Ana")]));
    later(&mut app);
    app.update(Message::Event(Event::GuestStarted(Ok(
        VideoFeed::detached(),
    ))));
    assert!(event(&mut app, members(&[(0, "Dani"), (1, "Ana"), (2, "Eva")])).is_empty());
}

#[test]
fn bursts_are_coalesced_by_priority() {
    let mut app = hosting();
    let mut heard = Vec::new();
    for guest in 1..=5 {
        heard.extend(event(&mut app, guest_joined(guest, "Bea")));
        app.now += COALESCE / 10;
    }
    assert_eq!(heard, [SoundEvent::MemberJoined], "only once");
    assert_eq!(
        event(
            &mut app,
            Event::JoinRequested {
                from_user: 30,
                from_name: "Dani".into(),
            }
        ),
        [SoundEvent::JoinRequest],
        "a join request is heard even if someone just joined"
    );
    assert!(event(&mut app, guest_joined(6, "Eva")).is_empty());
    later(&mut app);
    assert_eq!(
        event(&mut app, guest_joined(7, "Fran")),
        [SoundEvent::MemberJoined]
    );
}

#[test]
fn join_requests_sound_only_for_the_host() {
    let request = || Event::JoinRequested {
        from_user: 30,
        from_name: "Dani".into(),
    };
    let mut app = app();
    assert!(
        event(&mut app, request()).is_empty(),
        "no room here, only the notice"
    );
    let mut app = watching();
    assert!(event(&mut app, request()).is_empty(), "as a guest, never");
    let mut app = hosting();
    assert_eq!(event(&mut app, request()), [SoundEvent::JoinRequest]);
}

#[test]
fn invitations_admissions_and_handovers() {
    let invited = |from_user: u64| {
        Event::Invited(Invitation {
            from_user,
            from_name: "Bea".into(),
            code: "K7Q2MZ".into(),
        })
    };
    let mut app = app();
    assert_eq!(event(&mut app, invited(2)), [SoundEvent::Invitation]);
    later(&mut app);
    app.home.asked_at.insert(3, app.now);
    assert_eq!(event(&mut app, invited(3)), [SoundEvent::Admitted]);

    let mut app = watching();
    assert_eq!(
        event(&mut app, Event::Guest(SessionEvent::HandoffOffered)),
        [SoundEvent::Invitation]
    );
    later(&mut app);
    assert!(
        event(
            &mut app,
            Event::Guest(SessionEvent::MoveToRoom {
                code: "NEWRM2".into(),
                host_name: "Carla".into(),
            })
        )
        .is_empty(),
        "moving to another host's room makes no sound"
    );
    let mut app = watching();
    app.host.takeover = host::Takeover::Replied("NEWRM2".into());
    assert_eq!(
        event(
            &mut app,
            Event::Guest(SessionEvent::MoveToRoom {
                code: "NEWRM2".into(),
                host_name: "Ana".into(),
            })
        ),
        [SoundEvent::BecameHost]
    );
}

#[test]
fn new_friend_requests_sound_once() {
    let mut app = app();
    assert!(event(&mut app, friends(&[(2, "Bea")])).is_empty());
    later(&mut app);
    assert_eq!(
        event(&mut app, friends(&[(2, "Bea"), (3, "Carla")])),
        [SoundEvent::FriendRequest]
    );
    later(&mut app);
    let effects = app.update(Message::Event(Event::FriendRequested {
        from_user: 4,
        from_name: "Dani".into(),
    }));
    assert_eq!(sounds(&effects), [SoundEvent::FriendRequest]);
    assert!(effects.contains(&Effect::LoadFriends), "{effects:?}");
    assert_eq!(app.toasts.len(), 1, "{:?}", app.toasts);
    later(&mut app);
    assert!(
        event(&mut app, friends(&[(2, "Bea"), (3, "Carla"), (4, "Dani")])).is_empty(),
        "the list that arrives later is already known"
    );
    assert!(
        event(
            &mut app,
            Event::FriendRequested {
                from_user: 4,
                from_name: "Dani".into(),
            }
        )
        .is_empty()
    );
    assert_eq!(app.toasts.len(), 1, "nor another notice");
}
