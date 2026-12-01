use super::*;

pub(crate) fn guest_relay(app: &mut App) {
    crate::ui::screens::guest::shots::video(app);
    let candidates = failed_candidates();
    let reason = DirectAttempt {
        connection: None,
        candidates: candidates.clone(),
    }
    .relay_reason();
    guest_event(
        app,
        SessionEvent::PortMapping {
            report: MappingReport {
                gateway: Some("192.168.1.1".parse().expect("address")),
                internal: Some("192.168.1.20:50432".parse().expect("address")),
                outcome: MappingOutcome::NoResponse,
            },
        },
    );
    guest_event(
        app,
        SessionEvent::Candidates {
            guest: None,
            candidates,
            relay_reason: Some(reason),
        },
    );
    guest_event(
        app,
        SessionEvent::Connected {
            path: Path::Relayed,
            remote: "198.51.100.200:4433".parse().expect("address"),
        },
    );
    guest_event(
        app,
        SessionEvent::LinkProbe {
            guest: None,
            kbps: 94_000,
            lost: 1,
            sent: 64,
        },
    );
    app.update(Message::Event(Event::GuestStats(Box::new(stats(
        15_400, "relay", 41.0,
    )))));
    app.update(Message::Event(Event::Doctor(sample_doctor())));
    back_in_time(app, 12);
    app.update(Message::Diagnostics(Msg::Open));
    app.toasts.clear();
}

pub(crate) fn guest_direct(app: &mut App) {
    crate::ui::screens::guest::shots::video(app);
    guest_event(
        app,
        SessionEvent::PortMapping {
            report: MappingReport {
                gateway: Some("192.168.1.1".parse().expect("address")),
                internal: Some("192.168.1.20:50432".parse().expect("address")),
                outcome: MappingOutcome::Mapped(Mapping {
                    external: "203.0.113.5:50432".parse().expect("address"),
                    protocol: MappingProtocol::Pcp,
                    lifetime: Some(Duration::from_secs(7200)),
                }),
            },
        },
    );
    guest_event(
        app,
        SessionEvent::Candidates {
            guest: None,
            candidates: vec![
                candidate("[2001:db8::10]:50432", CandidateOutcome::Cancelled),
                candidate("192.0.2.10:4433", CandidateOutcome::Connected),
                candidate("192.168.1.20:50432", CandidateOutcome::NoResponse),
            ],
            relay_reason: None,
        },
    );
    guest_event(
        app,
        SessionEvent::LinkProbe {
            guest: None,
            kbps: 240_000,
            lost: 0,
            sent: 64,
        },
    );
    app.update(Message::Event(Event::GuestStats(Box::new(stats(
        5_200, "direct", 13.8,
    )))));
    app.update(Message::Event(Event::Doctor(sample_doctor())));
    back_in_time(app, 4);
    app.update(Message::Diagnostics(Msg::Open));
    app.toasts.clear();
}

pub(crate) fn lobby(app: &mut App) {
    crate::ui::screens::home::shots::home(app);
    app.update(Message::Event(Event::ServerStatus {
        rtt_ms: Some(12.4),
        online: true,
    }));
    app.update(Message::Event(Event::Doctor(sample_doctor())));
    app.update(Message::Diagnostics(Msg::Open));
    app.toasts.clear();
}

pub(crate) fn host(app: &mut App) {
    crate::ui::screens::host::shots::host_room(app);
    let host_event = |app: &mut App, event: SessionEvent| {
        app.update(Message::Event(Event::Host(event)));
    };
    host_event(
        app,
        SessionEvent::PortMapping {
            report: MappingReport {
                gateway: Some("192.168.1.1".parse().expect("address")),
                internal: Some("192.168.1.30:50500".parse().expect("address")),
                outcome: MappingOutcome::Mapped(Mapping {
                    external: "203.0.113.8:50500".parse().expect("address"),
                    protocol: MappingProtocol::Upnp,
                    lifetime: None,
                }),
            },
        },
    );
    host_event(
        app,
        SessionEvent::Candidates {
            guest: Some(GuestId(1)),
            candidates: vec![candidate("192.0.2.24:50412", CandidateOutcome::Connected)],
            relay_reason: None,
        },
    );
    let failed = vec![
        candidate("198.51.100.9:50433", CandidateOutcome::NoResponse),
        candidate("100.64.3.4:50433", CandidateOutcome::NoResponse),
    ];
    let reason = DirectAttempt {
        connection: None,
        candidates: failed.clone(),
    }
    .relay_reason();
    host_event(
        app,
        SessionEvent::Candidates {
            guest: Some(GuestId(2)),
            candidates: failed,
            relay_reason: Some(reason),
        },
    );
    host_event(
        app,
        SessionEvent::LinkProbe {
            guest: Some(GuestId(2)),
            kbps: 21_000,
            lost: 3,
            sent: 64,
        },
    );
    if let Some(status) = app.diagnostics.host.statuses.first_mut() {
        status.input = coroom_session::latency::InputLatency {
            samples: 600,
            p50_us: 7_400,
            p95_us: 11_900,
            ..Default::default()
        };
    }
    app.update(Message::Event(Event::Doctor(sample_doctor())));
    app.update(Message::Diagnostics(Msg::Open));
    app.toasts.clear();
}
