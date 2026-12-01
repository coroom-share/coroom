use super::*;

#[test]
fn taking_the_room_over_is_silent_for_the_new_host() {
    let mut app = watching();
    event(
        &mut app,
        members_of(&[
            (0, 10, "Bea"),
            (1, 20, "Ana"),
            (2, 12, "Carla"),
            (3, 13, "Dani"),
        ]),
    );
    later(&mut app);
    app.update(Message::Event(Event::Guest(SessionEvent::HandoffOffered)));
    app.update(Message::ConfirmDialog);
    app.update(Message::Event(Event::HostStarted(
        Ok(VideoFeed::detached()),
    )));
    app.update(Message::Event(Event::Host(SessionEvent::RoomCreated {
        code: "NEWRM2".into(),
        fingerprint: "ab".repeat(32),
    })));
    assert_eq!(app.host.takeover, host::Takeover::Replied("NEWRM2".into()));
    later(&mut app);
    let joined = |guest: u32, user: u64, name: &str| {
        Event::Host(SessionEvent::GuestJoined {
            guest: GuestId(guest),
            user,
            name: name.into(),
            fingerprint: "ab".repeat(32),
            safety_number: SafetyNumber::between(&[1; 32], &[2; 32]),
            permissions: Permissions::VIEW_ONLY,
        })
    };
    assert!(
        event(&mut app, joined(1, 12, "Carla")).is_empty(),
        "Carla arrives before the confirmation"
    );
    assert!(
        event(
            &mut app,
            members_of(&[(0, 10, "Bea"), (1, 20, "Ana"), (3, 13, "Dani")])
        )
        .is_empty(),
        "in the other one, Carla leaving makes no sound"
    );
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
    later(&mut app);
    assert!(event(&mut app, Event::GuestEnded(None)).is_empty());
    assert!(event(&mut app, joined(2, 13, "Dani")).is_empty());
    assert!(
        event(&mut app, joined(3, 10, "Bea")).is_empty(),
        "the previous host"
    );
    later(&mut app);
    assert_eq!(
        event(&mut app, joined(4, 40, "Eva")),
        [SoundEvent::MemberJoined]
    );
    later(&mut app);
    assert_eq!(
        event(&mut app, joined(5, 13, "Dani")),
        [SoundEvent::MemberJoined],
        "Dani comes back: now it is an arrival"
    );
}

#[test]
fn a_friend_request_before_the_first_list_sounds_once() {
    let mut app = app();
    assert_eq!(
        event(
            &mut app,
            Event::FriendRequested {
                from_user: 4,
                from_name: "Dani".into(),
            }
        ),
        [SoundEvent::FriendRequest]
    );
    later(&mut app);
    assert!(
        event(&mut app, friends(&[(2, "Bea"), (4, "Dani")])).is_empty(),
        "Bea was already there and Dani already sounded"
    );
    later(&mut app);
    assert_eq!(
        event(&mut app, friends(&[(2, "Bea"), (4, "Dani"), (5, "Eva")])),
        [SoundEvent::FriendRequest]
    );
}

#[test]
fn silenced_notifications_never_ask_to_sound() {
    let mut app = hosting();
    app.settings.notifications.member_joined.tone = SoundChoice::Off;
    assert!(event(&mut app, guest_joined(1, "Bea")).is_empty());
    assert_eq!(
        event(
            &mut app,
            Event::Host(SessionEvent::GuestLeft {
                guest: GuestId(1),
                kicked: false,
            })
        ),
        [SoundEvent::MemberLeft]
    );
    later(&mut app);
    app.settings.notifications.volume = 0;
    assert!(
        event(
            &mut app,
            Event::JoinRequested {
                from_user: 30,
                from_name: "Dani".into(),
            }
        )
        .is_empty()
    );
}
