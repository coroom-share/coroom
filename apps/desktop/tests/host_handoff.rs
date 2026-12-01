#[path = "common/host.rs"]
mod support;

use support::*;

#[test]
fn the_host_hands_the_room_over_and_joins_the_new_one() {
    let mut app = app();
    app.account = Some(account());
    open_room(&mut app);
    app.update(Message::Host(Msg::GuestMenu(
        GuestId(1),
        GuestAction::Handoff,
    )));
    assert!(matches!(&app.dialog, Some(Dialog::OfferHandoff { name, .. }) if name == "Bea"));
    assert_eq!(
        app.update(Message::ConfirmDialog),
        [Effect::OfferHandoff(GuestId(1))]
    );
    assert_eq!(
        app.update(Message::Event(Event::Host(SessionEvent::HandoffReply {
            guest: GuestId(2),
            code: Some("ABCDEF".into()),
        }))),
        [Effect::CancelHandoff(GuestId(2))]
    );
    assert_eq!(
        app.update(Message::Event(Event::Host(SessionEvent::HandoffReply {
            guest: GuestId(1),
            code: Some("ABCDEF".into()),
        }))),
        [Effect::HandOver {
            code: "ABCDEF".into(),
            host_name: "Bea".into(),
        }]
    );
    assert!(app.update(Message::Host(Msg::CancelHandoff)).is_empty());
    app.update(Message::Event(Event::Host(SessionEvent::GuestLeft {
        guest: GuestId(1),
        kicked: false,
    })));
    assert!(app.host.handoff.is_some() && app.host.handing_over);
    assert_eq!(
        app.update(Message::Event(Event::HandedOver(Ok("ABCDEF".into())))),
        [Effect::StopHost]
    );
    let effects = app.update(Message::Event(Event::HostEnded(None)));
    assert_eq!(effects, [Effect::StopLobby, Effect::Join("ABCDEF".into())]);
    assert_eq!(app.screen, Screen::Guest);
    assert!(app.host.room.is_none());
    assert!(app.host.handoff.is_none() && !app.host.handing_over);
}

#[test]
fn a_pending_handoff_can_be_withdrawn_or_ends_when_the_guest_leaves() {
    let mut app = app();
    open_room(&mut app);
    app.update(Message::Host(Msg::Handoff(GuestId(1))));
    app.update(Message::ConfirmDialog);
    assert_eq!(app.host.handoff, Some((GuestId(1), "Bea".to_owned())));
    assert_eq!(
        app.update(Message::Host(Msg::CancelHandoff)),
        [Effect::CancelHandoff(GuestId(1))]
    );
    assert!(app.host.handoff.is_none());
    assert_eq!(
        app.update(Message::Event(Event::Host(SessionEvent::HandoffReply {
            guest: GuestId(1),
            code: Some("ABCDEF".into()),
        }))),
        [Effect::CancelHandoff(GuestId(1))]
    );
    assert!(
        app.update(Message::Event(Event::Host(SessionEvent::HandoffReply {
            guest: GuestId(1),
            code: None,
        })))
        .is_empty()
    );
    app.update(Message::Host(Msg::Handoff(GuestId(2))));
    app.update(Message::ConfirmDialog);
    app.update(Message::Event(Event::Host(SessionEvent::GuestLeft {
        guest: GuestId(2),
        kicked: false,
    })));
    assert!(app.host.handoff.is_none());
    app.update(Message::Host(Msg::Handoff(GuestId(1))));
    assert!(matches!(&app.dialog, Some(Dialog::OfferHandoff { name, .. }) if name == "Bea"));
}

#[test]
fn the_hosts_own_mute_follows_it_to_the_new_room() {
    let mut app = app();
    app.account = Some(account());
    open_room(&mut app);
    app.update(Message::Host(Msg::SelfMute(true)));
    app.update(Message::Host(Msg::Handoff(GuestId(1))));
    app.update(Message::ConfirmDialog);
    app.update(Message::Event(Event::Host(SessionEvent::HandoffReply {
        guest: GuestId(1),
        code: Some("ABCDEF".into()),
    })));
    app.update(Message::Event(Event::HandedOver(Ok("ABCDEF".into()))));
    app.update(Message::Event(Event::HostEnded(None)));
    let effects = app.update(Message::Event(Event::GuestStarted(Ok(
        VideoFeed::detached(),
    ))));
    assert!(
        effects.contains(&Effect::SetMicMuted {
            host: false,
            muted: true
        }),
        "{effects:?}"
    );
}
