use super::*;

#[test]
fn events_build_the_route_candidates_and_stages() {
    let mut app = base(Mode::Light, Fonts::default());
    shots::guest_relay(&mut app);
    let guest = &app.diagnostics.guest;
    assert_eq!(guest.route.path, Some(Path::Relayed));
    assert_eq!(guest.route.candidates.len(), 4);
    assert!(guest.route.relay_reason.is_some());
    assert_eq!(
        relay_why(&guest.route).as_deref(),
        Some("none of the 4 addresses worked (2 with no response, 1 with errors, 1 untried)")
    );
    assert!(guest.route.tried_at.is_some());
    assert_eq!(
        guest.route.probe,
        Some(Probe {
            kbps: 94_000,
            lost: 1,
            sent: 64
        })
    );
    assert!(matches!(
        guest.mapping.as_ref().map(|report| &report.outcome),
        Some(MappingOutcome::NoResponse)
    ));
    let summary = guest.summary.as_ref().expect("summary");
    let p50 = groups(summary, Percentile::P50).expect("stages");
    assert_eq!(p50[0], 7_300);
    assert_eq!(p50[1], 400);
    assert!(p50[2] >= 15_400);
    assert_eq!(p50[3], 2_660);
    assert_eq!(p50[4], 6_000);
    let lines = guest_lines(&app);
    assert_eq!(lines.len(), 6);
    assert_eq!(lines[5].result, t!("diagnostics-result-in-usage"));
    assert!(
        lines[..5]
            .iter()
            .all(|line| line.tone != Some(Tone::Success))
    );
    app.update(Message::Event(Event::GuestEnded(None)));
    assert_eq!(app.diagnostics.guest, GuestSide::default());
}

#[test]
fn the_host_keeps_one_route_per_guest() {
    let mut app = base(Mode::Light, Fonts::default());
    shots::host(&mut app);
    let host = &app.diagnostics.host;
    assert_eq!(host.statuses.len(), 2);
    assert_eq!(host.routes.len(), 2);
    assert!(host.routes[&GuestId(2)].relay_reason.is_some());
    app.update(Message::Event(Event::Host(SessionEvent::GuestLeft {
        guest: GuestId(2),
        kicked: false,
    })));
    assert_eq!(app.diagnostics.host.routes.len(), 1);
    assert_eq!(app.diagnostics.host.statuses.len(), 1);
}

#[test]
fn retry_reconnects_only_as_guest() {
    let mut app = base(Mode::Light, Fonts::default());
    signed_in(&mut app, crate::ui::app::Page::Home);
    assert!(app.update(Message::Diagnostics(Msg::Retry)).is_empty());
    let mut host = base(Mode::Light, Fonts::default());
    shots::host(&mut host);
    assert!(host.update(Message::Diagnostics(Msg::Retry)).is_empty());
    let mut guest = base(Mode::Light, Fonts::default());
    shots::guest_relay(&mut guest);
    assert_eq!(
        guest.update(Message::Diagnostics(Msg::Retry)),
        [Effect::Reconnect]
    );
    guest.update(Message::Event(Event::Guest(SessionEvent::Reconnecting {
        attempt: 1,
        of: 5,
        retry_in: std::time::Duration::from_millis(500),
        reason: "test".to_owned(),
    })));
    assert!(guest.update(Message::Diagnostics(Msg::Retry)).is_empty());
    guest.update(Message::Event(Event::Guest(SessionEvent::Reconnected {
        path: Path::Direct,
    })));
    assert_eq!(guest.diagnostics.guest.reconnecting, None);
    assert_eq!(guest.diagnostics.guest.route.path, Some(Path::Direct));
}

#[test]
fn raw_errors_stay_out_of_the_lines_and_go_to_the_report() {
    let mut app = base(Mode::Light, Fonts::default());
    shots::guest_relay(&mut app);
    let lines = guest_lines(&app);
    let failed = lines
        .iter()
        .find(|line| line.detail.is_some())
        .expect("a failed address");
    assert_eq!(failed.explanation, t!("diagnostics-failure-err"));
    let detail = failed.detail.clone().unwrap_or_default();
    assert!(!detail.contains("192.168.1.20"), "{detail}");
    let mut out = Vec::new();
    push_lines(&mut out, &lines, &[], "");
    assert!(out.iter().any(|row| row.ends_with(&format!("({detail})"))));
    let route = Route {
        relay_reason: Some("handshake timed out".into()),
        ..Route::default()
    };
    let why = relay_why(&route).unwrap_or_default();
    assert!(why.contains(t!("diagnostics-reason-other")), "{why}");
    assert!(!why.contains("handshake"), "{why}");
    assert_eq!(relay_detail(&route).as_deref(), Some("handshake timed out"));
}

#[test]
fn the_scenes_show_the_dialog_settled() {
    for (name, build) in shots::BUILDERS {
        let mut app = base(Mode::Light, Fonts::default());
        build(&mut app);
        assert!(app.diagnostics.open, "{name}");
        assert_eq!(app.overlay_shown(), 1.0, "{name}: past its entry");
    }
}
