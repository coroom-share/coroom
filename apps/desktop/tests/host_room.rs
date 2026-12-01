#[path = "common/host.rs"]
mod support;

use support::*;

#[test]
fn the_screen_does_not_lock_while_sharing() {
    let mut app = app();
    assert!(!app.wants_idle_inhibit());
    open_room(&mut app);
    assert!(app.wants_idle_inhibit());
    app.update(Message::Host(Msg::StopSharing));
    assert!(!app.wants_idle_inhibit(), "solo voz: nada que capturar");
}

#[test]
fn a_closed_source_leaves_a_voice_room() {
    let mut app = app();
    open_room(&mut app);
    assert!(app.sharing_screen());
    app.toasts.clear();
    app.update(Message::Event(Event::Host(SessionEvent::SourceLost)));
    assert_eq!(app.host.source(), SourceChoice::Nothing);
    assert!(!app.sharing_screen());
    assert_eq!(app.toasts.len(), 1, "avisa una vez");
}

#[test]
fn an_open_room_is_not_left_by_accident() {
    let mut app = app();
    app.account = Some(account());
    open_room(&mut app);
    let effects = app.update(Message::SwitchServer);
    assert!(effects.is_empty(), "{effects:?}");
    assert!(matches!(
        app.dialog,
        Some(coroom_desktop::ui::app::Dialog::SwitchServerWhileHosting)
    ));
    app.update(Message::CloseDialog);
    assert!(app.host.is_open(), "cancelar deja la sala abierta");

    use coroom_desktop::ui::screens::home::Msg as HomeMsg;
    app.update(Message::Home(HomeMsg::Code("K7Q2MZ".into())));
    assert!(app.update(Message::Home(HomeMsg::Join)).is_empty());
    assert!(
        app.update(Message::Home(HomeMsg::Accept("K7Q2MZ".into())))
            .is_empty()
    );
    assert!(app.guest.is_none());

    let effects = app.update(Message::SwitchServer);
    assert!(effects.is_empty());
    let effects = app.update(Message::ConfirmDialog);
    assert!(
        effects.iter().any(|e| matches!(e, Effect::StopHost)),
        "{effects:?}"
    );
}

#[test]
fn the_own_mute_does_not_flicker_and_the_voice_shows_from_the_start() {
    let mut app = app();
    app.settings.audio.host_voice = true;
    app.update(Message::Host(Msg::Start));
    app.update(Message::Event(Event::HostStarted(
        Ok(VideoFeed::detached()),
    )));
    let voice = |app: &App| app.host.room.as_ref().expect("sala").voice.clone();
    assert!(voice(&app).enabled, "con la voz pedida, desde el principio");
    assert!(!voice(&app).mic_muted);
    app.update(Message::Host(Msg::SelfMute(true)));
    assert!(voice(&app).mic_muted);
    let listed = |muted: bool| HostVoice {
        enabled: true,
        mic_muted: muted,
        talkers: Vec::new(),
    };
    app.update(Message::Event(Event::HostGuests(Vec::new(), listed(false))));
    assert!(voice(&app).mic_muted);
    app.update(Message::Event(Event::HostGuests(Vec::new(), listed(true))));
    assert!(voice(&app).mic_muted);
    app.update(Message::Event(Event::HostGuests(Vec::new(), listed(false))));
    assert!(!voice(&app).mic_muted);
}

#[test]
fn the_room_is_not_offered_to_a_guest_that_cannot_host() {
    let mut app = app();
    open_room(&mut app);
    let phone = GuestStatus {
        can_host: false,
        ..status(2, "Carla")
    };
    app.update(Message::Event(Event::HostGuests(
        vec![status(1, "Bea"), phone],
        HostVoice::default(),
    )));
    assert!(
        app.update(Message::Host(Msg::Handoff(GuestId(2))))
            .is_empty()
    );
    assert!(app.dialog.is_none() && app.host.handoff.is_none());
    app.update(Message::Host(Msg::Handoff(GuestId(1))));
    assert!(matches!(&app.dialog, Some(Dialog::OfferHandoff { name, .. }) if name == "Bea"));
}

#[test]
fn a_declined_handoff_changes_nothing() {
    let mut app = app();
    open_room(&mut app);
    app.update(Message::Host(Msg::Handoff(GuestId(2))));
    app.update(Message::ConfirmDialog);
    assert!(
        app.update(Message::Event(Event::Host(SessionEvent::HandoffReply {
            guest: GuestId(2),
            code: None,
        })))
        .is_empty()
    );
    assert!(app.host.handoff.is_none());
    assert!(app.host.room.is_some());
    assert!(
        app.toasts
            .iter()
            .any(|t| t.text == "Carla didn’t accept the room.")
    );
}
