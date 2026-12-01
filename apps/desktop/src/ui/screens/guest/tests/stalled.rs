use super::*;

fn alert(app: &App) -> Option<Alert> {
    app.guest.as_ref().and_then(State::alert)
}

fn facts(app: &App) -> String {
    bar_facts(app.guest.as_ref().expect("guest"))
}

fn stall(app: &mut App, stalled: bool) {
    app.update(Message::Event(Event::Guest(SessionEvent::VideoStalled(
        stalled,
    ))));
}

#[test]
fn a_stalled_video_is_said_over_the_dimmed_frame_until_it_is_back() {
    let mut app = watching();
    let start = app.now;
    stall(&mut app, true);
    assert_eq!(alert(&app), None, "a short hiccup says nothing");
    app.now = start + STALL_CUE;
    app.update(Message::Tick);
    assert_eq!(alert(&app), Some(Alert::NoVideo));
    assert_eq!(Alert::NoVideo.text(), "No video. Retrying…");
    assert!(Alert::NoVideo.action().is_none());
    assert!(facts(&app).ends_with("· —"), "{}", facts(&app));
    stall(&mut app, false);
    assert_eq!(alert(&app), None);
    assert!(!facts(&app).ends_with("—"));
}

#[test]
fn a_lost_connection_dims_the_frame_and_ends_in_join_again() {
    let mut app = watching();
    app.update(Message::Event(Event::Guest(SessionEvent::Reconnecting {
        attempt: 1,
        of: 5,
        retry_in: Duration::from_secs(1),
        reason: "red".into(),
    })));
    assert_eq!(alert(&app), Some(Alert::ConnectionLost));
    assert_eq!(Alert::ConnectionLost.text(), "Connection lost.");
    assert!(Alert::ConnectionLost.action().is_none());
    assert!(facts(&app).ends_with("· —"));
    app.update(Message::Event(Event::GuestEnded(Some(GuestEnd::from(
        SessionError::Network("timeout".into()),
    )))));
    assert!(app.dialog.is_none(), "no dialog: the pill says it");
    assert_eq!(app.screen, Screen::Guest);
    assert_eq!(alert(&app), Some(Alert::Unreachable));
    assert_eq!(pill_label(&app), ("Offline".to_owned(), Some(Tone::Error)));
    let (label, _) = Alert::Unreachable.action().expect("button");
    assert_eq!(label, "Join again");
    let effects = app.update(Message::Guest(Msg::JoinAgain));
    assert!(
        effects.contains(&Effect::Join("K7Q2MZ".into())),
        "{effects:?}"
    );
    let state = app.guest.as_ref().expect("guest");
    assert!(state.alert().is_none() && state.phase == Phase::Connecting);
}

#[test]
fn leaving_an_unreachable_room_closes_it_at_once() {
    let mut app = watching();
    app.update(Message::Event(Event::GuestEnded(Some(GuestEnd::from(
        SessionError::Network("timeout".into()),
    )))));
    leave(&mut app);
    assert!(app.guest.is_none());
}
