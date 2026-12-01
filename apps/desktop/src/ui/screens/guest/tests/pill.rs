use super::*;

#[test]
fn corrupt_video_is_noticed_once_per_period() {
    let start = Instant::now();
    let (mut window, mut last) = (None, None);
    assert!(!corrupt_video_notice(&mut window, &mut last, 0, start));
    let t1 = start + DECODE_WINDOW;
    assert!(!corrupt_video_notice(&mut window, &mut last, 3, t1));
    let t2 = t1 + DECODE_WINDOW;
    assert!(corrupt_video_notice(&mut window, &mut last, 40, t2));
    let t3 = t2 + DECODE_WINDOW;
    assert!(!corrupt_video_notice(&mut window, &mut last, 80, t3));
    let t4 = t2 + CORRUPT_NOTICE_PERIOD + DECODE_WINDOW;
    assert!(corrupt_video_notice(&mut window, &mut last, 200, t4));
}

#[test]
fn the_pill_key_ignores_numbers_but_not_the_kind_of_text() {
    let key = |parts: &[Option<&str>]| pill_key("all", parts);
    assert_eq!(
        key(&[Some("148 ms"), Some("Directa")]),
        key(&[Some("9 ms"), Some("Directa")])
    );
    assert_eq!(
        key(&[Some("48 ms"), None, Some("2 %")]),
        key(&[Some("3 ms"), None, Some("12 %")])
    );
    assert_ne!(
        key(&[Some("Midiendo"), Some("Directa")]),
        key(&[Some("48 ms"), Some("Directa")])
    );
    assert_ne!(
        key(&[Some("48 ms"), Some("Directa")]),
        key(&[Some("48 ms"), None])
    );
    assert_ne!(
        pill_key("lead", &[Some("48 ms")]),
        pill_key("all", &[Some("48 ms")])
    );
}

#[test]
fn the_pill_follows_route_level_and_reconnection() {
    let mut app = app();
    start(&mut app, "K7Q2MZ".into());
    assert_eq!(pill_label(&app), ("Connecting…".to_owned(), None));
    let mut app = watching();
    assert_eq!(
        pill_label(&app),
        ("14 ms · Direct".to_owned(), Some(Tone::Success))
    );
    assert_eq!(
        app.guest.as_ref().and_then(State::level),
        Some(stats::latency(13.8).1)
    );
    app.update(Message::Event(Event::Guest(SessionEvent::Candidates {
        guest: None,
        candidates: Vec::new(),
        relay_reason: Some(
            "no address answered: the NAT of one of the two does not open (CGNAT)".into(),
        ),
    })));
    app.update(Message::Event(Event::Guest(SessionEvent::Reconnected {
        path: Path::Relayed,
    })));
    set_added(&mut app, 82, 0.2, 61.0);
    assert_eq!(
        pill_label(&app),
        ("61 ms · Relay · CGNAT".to_owned(), Some(Tone::Warning))
    );
    set_added(&mut app, 131, 4.0, 95.0);
    assert_eq!(
        pill_label(&app),
        ("95 ms · Relay · loss 4 %".to_owned(), Some(Tone::Error))
    );
    set_added(&mut app, 131, 0.2, 95.0);
    assert_eq!(pill_label(&app).0, "95 ms · Relay · CGNAT");
    app.update(Message::Event(Event::Guest(SessionEvent::Reconnecting {
        attempt: 1,
        of: 5,
        retry_in: Duration::from_millis(2_400),
        reason: "red".into(),
    })));
    assert_eq!(pill_label(&app), ("Reconnecting · 3 s".to_owned(), None));
    let mut app = watching();
    let mut stats = shots::sample_stats();
    stats.summary.link = None;
    app.update(Message::Event(Event::GuestStats(Box::new(stats))));
    assert_eq!(pill_label(&app).0, "Measuring · Direct");
}

#[test]
fn the_pill_hides_with_the_bar_only_in_fullscreen() {
    let mut app = watching();
    app.now += motion::BAR_HIDE + Duration::from_millis(1);
    let state = app.guest.as_ref().expect("invitado");
    assert!(!state.bar_visible(app.now));
    assert!(state.pill_visible(app.now, false), "en ventana, fija");
    assert!(
        !state.pill_visible(app.now, true),
        "a pantalla completa, se va"
    );
    app.update(Message::PointerMoved);
    let state = app.guest.as_ref().expect("invitado");
    assert!(
        state.pill_visible(app.now, true),
        "y vuelve al mover el ratón"
    );
}

#[test]
fn a_stalled_video_says_so_until_it_is_back() {
    let mut app = watching();
    let normal = pill_label(&app);
    app.update(Message::Event(Event::Guest(SessionEvent::VideoStalled(
        true,
    ))));
    assert_eq!(
        pill_label(&app),
        (
            "Video stalled · Direct · recovering…".to_owned(),
            Some(Tone::Warning)
        )
    );
    let pill = pill(app.guest.as_ref().expect("guest"), app.now);
    assert!(pill.reconnecting);
    assert_eq!(pill.reason.as_deref(), Some("recovering…"));
    app.update(Message::Event(Event::Guest(SessionEvent::VideoStalled(
        false,
    ))));
    assert_eq!(pill_label(&app), normal);
}
