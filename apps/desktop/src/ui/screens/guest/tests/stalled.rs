use super::*;

#[test]
fn the_stalled_cue_shows_over_immersive_play_and_leaves_after_recovery() {
    let mut app = watching();
    let motion = Motion::FULL;
    let start = app.now;
    let cue = |app: &App, at: Instant| {
        app.guest
            .as_ref()
            .expect("guest")
            .stall_cue(at, app.fullscreen, motion)
    };
    app.update(Message::Event(Event::Guest(SessionEvent::VideoStalled(
        true,
    ))));
    assert_eq!(
        cue(&app, start),
        None,
        "the pill says it while the bar is shown"
    );
    app.guest.as_mut().expect("guest").immersive = true;
    assert_eq!(cue(&app, start + Duration::from_millis(100)), None);
    assert_eq!(cue(&app, start + STALL_CUE), Some(0.0));
    app.now = start + Duration::from_secs(2);
    app.update(Message::Event(Event::Guest(SessionEvent::VideoStalled(
        false,
    ))));
    assert_eq!(
        cue(&app, app.now),
        None,
        "while the game has the input there is no motion: it leaves at once"
    );
    let mut app = watching();
    app.fullscreen = true;
    let start = app.now + Duration::from_secs(30);
    app.now = start;
    app.update(Message::Event(Event::Guest(SessionEvent::VideoStalled(
        true,
    ))));
    assert_eq!(
        cue(&app, start + STALL_CUE),
        Some(0.0),
        "fullscreen, bar hidden"
    );
    app.now = start + Duration::from_secs(2);
    app.update(Message::Event(Event::Guest(SessionEvent::VideoStalled(
        false,
    ))));
    let leaving = cue(&app, app.now + Duration::from_millis(100)).expect("sliding out");
    assert!(leaving > 0.0 && leaving < 1.0, "{leaving}");
    assert_eq!(cue(&app, app.now + STALL_EXIT), None);
}

#[test]
fn a_short_hiccup_never_shows_the_cue() {
    let mut app = watching();
    let start = app.now;
    app.guest.as_mut().expect("guest").immersive = true;
    app.update(Message::Event(Event::Guest(SessionEvent::VideoStalled(
        true,
    ))));
    app.now = start + Duration::from_millis(200);
    app.update(Message::Event(Event::Guest(SessionEvent::VideoStalled(
        false,
    ))));
    let state = app.guest.as_ref().expect("guest");
    for after in [0, 100, 600] {
        let at = app.now + Duration::from_millis(after);
        assert_eq!(state.stall_cue(at, app.fullscreen, Motion::FULL), None);
    }
}
