use super::*;

#[test]
fn a_withdrawn_offer_closes_the_dialog_and_the_new_room() {
    let mut app = watching();
    app.account = Some(crate::ui::app::tests::account());
    app.update(Message::Event(Event::Guest(SessionEvent::HandoffOffered)));
    let effects = app.update(Message::Event(Event::Guest(SessionEvent::HandoffCancelled)));
    assert!(effects.is_empty(), "{effects:?}");
    assert!(app.dialog.is_none());
    assert!(
        app.toasts
            .iter()
            .any(|t| t.text.contains("no longer handing the room"))
    );

    app.update(Message::Event(Event::Guest(SessionEvent::HandoffOffered)));
    app.update(Message::ConfirmDialog);
    assert!(
        app.update(Message::Event(Event::Guest(SessionEvent::HandoffCancelled)))
            .is_empty()
    );
    let effects = app.update(Message::Event(Event::HostStarted(
        Ok(VideoFeed::detached()),
    )));
    assert!(effects.contains(&Effect::StopHost), "{effects:?}");
    assert!(
        !app.update(Message::Event(Event::Host(SessionEvent::RoomCreated {
            code: "NEWRM2".into(),
            fingerprint: "ab".repeat(32),
        })))
        .iter()
        .any(|e| matches!(e, Effect::ReplyHandoff(_)))
    );
    app.update(Message::Event(Event::HostEnded(None)));
    assert!(app.guest.is_some(), "sigue de invitado");

    app.update(Message::Event(Event::Guest(SessionEvent::HandoffOffered)));
    app.update(Message::ConfirmDialog);
    app.update(Message::Event(Event::HostStarted(
        Ok(VideoFeed::detached()),
    )));
    app.update(Message::Event(Event::Host(SessionEvent::RoomCreated {
        code: "NEWRM3".into(),
        fingerprint: "ab".repeat(32),
    })));
    let effects = app.update(Message::Event(Event::Guest(SessionEvent::HandoffCancelled)));
    assert_eq!(effects, [Effect::StopHost]);
    assert!(app.guest.as_ref().is_some_and(|guest| !guest.leaving));
    app.toasts.clear();
    let effects = app.update(Message::Event(Event::HostEnded(None)));
    assert!(effects.is_empty(), "{effects:?}");
    assert!(app.toasts.is_empty(), "{:?}", app.toasts);
    assert_eq!(app.host.takeover, Takeover::None);
    assert!(app.guest.is_some());
}

#[test]
fn a_muted_guest_stays_muted_in_the_new_room() {
    let mut app = watching();
    let mut stats = shots::sample_stats();
    stats.mic_muted = true;
    app.update(Message::Event(Event::GuestStats(Box::new(stats))));
    app.update(Message::Event(Event::Guest(SessionEvent::MoveToRoom {
        code: "NEWRM2".into(),
        host_name: "Carla".into(),
    })));
    app.update(Message::Event(Event::GuestEnded(None)));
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
    app.update(Message::Guest(Msg::Leave));
    app.update(Message::ConfirmDialog);
    app.update(Message::Event(Event::GuestEnded(None)));
    start(&mut app, "OTRA22".into());
    let effects = app.update(Message::Event(Event::GuestStarted(Ok(
        VideoFeed::detached(),
    ))));
    assert!(
        !effects
            .iter()
            .any(|e| matches!(e, Effect::SetMicMuted { .. })),
        "{effects:?}"
    );
}
