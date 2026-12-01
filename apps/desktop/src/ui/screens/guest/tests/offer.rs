use super::*;

#[test]
fn accepting_the_room_opens_a_voice_room_and_answers_with_its_code() {
    let mut app = watching();
    app.account = Some(crate::ui::app::tests::account());
    app.update(Message::Event(Event::Guest(SessionEvent::Joined {
        host_name: "Bea".to_owned(),
        host_fingerprint: "b7".repeat(32),
        safety_number: crate::ui::shots::safety(),
    })));
    app.update(Message::Event(Event::Guest(SessionEvent::HandoffOffered)));
    assert!(matches!(&app.dialog, Some(Dialog::HandoffOffered { host }) if host == "Bea"));
    let effects = app.update(Message::ConfirmDialog);
    let [Effect::StartHost(request)] = effects.as_slice() else {
        panic!("{effects:?}");
    };
    assert_eq!(
        request.source,
        crate::ui::screens::host::SourceChoice::Nothing
    );
    assert_eq!(request.audio, coroom_session::audio::GameCapture::None);
    app.update(Message::Event(Event::HostStarted(
        Ok(VideoFeed::detached()),
    )));
    let effects = app.update(Message::Event(Event::Host(SessionEvent::RoomCreated {
        code: "NEWRM2".into(),
        fingerprint: "ab".repeat(32),
    })));
    assert!(
        effects.contains(&Effect::ReplyHandoff(Some("NEWRM2".into()))),
        "{effects:?}"
    );
    assert!(!effects.contains(&Effect::Leave), "{effects:?}");
    let effects = app.update(Message::Event(Event::Guest(SessionEvent::MoveToRoom {
        code: "NEWRM2".into(),
        host_name: "Ana".into(),
    })));
    assert!(effects.contains(&Effect::Leave), "{effects:?}");
    assert!(!effects.iter().any(|e| matches!(e, Effect::Join(_))));
    let effects = app.update(Message::Event(Event::GuestEnded(None)));
    assert!(!effects.contains(&Effect::StartLobby), "{effects:?}");
    assert!(!effects.iter().any(|e| matches!(e, Effect::Join(_))));
    assert_eq!((app.screen, app.page), (Screen::Main, Page::Host));
    assert!(app.dialog.is_none());
}

#[test]
fn after_answering_the_old_room_closing_is_expected() {
    let mut app = watching();
    app.account = Some(crate::ui::app::tests::account());
    app.update(Message::Event(Event::Guest(SessionEvent::HandoffOffered)));
    app.update(Message::ConfirmDialog);
    app.update(Message::Event(Event::HostStarted(
        Ok(VideoFeed::detached()),
    )));
    app.update(Message::Event(Event::Host(SessionEvent::RoomCreated {
        code: "NEWRM2".into(),
        fingerprint: "ab".repeat(32),
    })));
    app.update(Message::Event(Event::GuestEnded(None)));
    assert!(app.dialog.is_none(), "{:?}", app.dialog);
    assert_eq!((app.screen, app.page), (Screen::Main, Page::Host));
    assert!(app.host.room.is_some());
}

#[test]
fn closing_the_offer_declines_it() {
    let mut app = watching();
    app.update(Message::Event(Event::Guest(SessionEvent::HandoffOffered)));
    assert_eq!(
        app.update(Message::CloseDialog),
        [Effect::ReplyHandoff(None)]
    );
    assert!(app.dialog.is_none());
    app.update(Message::Guest(Msg::Leave));
    assert!(app.update(Message::CloseDialog).is_empty());
}

#[test]
fn declining_the_room_answers_no() {
    let mut app = watching();
    app.update(Message::Event(Event::Guest(SessionEvent::HandoffOffered)));
    assert_eq!(
        app.update(Message::Guest(Msg::DeclineHandoff)),
        [Effect::ReplyHandoff(None)]
    );
    assert!(app.dialog.is_none());
}

#[test]
fn moving_to_the_new_host_joins_its_room() {
    let mut app = watching();
    let effects = app.update(Message::Event(Event::Guest(SessionEvent::MoveToRoom {
        code: "NEWRM2".into(),
        host_name: "Carla".into(),
    })));
    assert!(effects.contains(&Effect::Leave), "{effects:?}");
    let effects = app.update(Message::Event(Event::GuestEnded(None)));
    assert_eq!(effects, [Effect::StopLobby, Effect::Join("NEWRM2".into())]);
    assert_eq!(app.guest.as_ref().map(|g| g.code.as_str()), Some("NEWRM2"));
    assert_eq!(app.screen, Screen::Guest);
}
