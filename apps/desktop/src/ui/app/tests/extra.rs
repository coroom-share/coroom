use super::*;

#[test]
fn updates_wait_for_the_room_to_close() {
    if crate::update::disabled_by_env() {
        return;
    }
    let mut app = zip_app();
    let release = zip_release();
    let effects = found(&mut app, &release);
    let download = |generation| {
        Effect::UpdateCommand(Command::Download {
            release: release.clone(),
            generation,
        })
    };
    let report =
        |generation, kind| Message::Event(Event::UpdateReport(Report { generation, kind }));
    assert!(effects.contains(&download(1)));
    app.update(report(
        1,
        ReportKind::Progress(crate::update::Progress::bytes(20_740_000, 61_000_000)),
    ));
    assert_eq!(
        app.update.updater.home_notice(),
        crate::update::HomeNotice::None,
        "while downloading, Home shows nothing"
    );

    app.host.starting = true;
    assert_eq!(
        app.update(Message::Tick),
        [Effect::UpdateCommand(Command::Pause)]
    );
    assert!(matches!(
        app.update.updater.stage(),
        crate::update::Stage::Paused(progress) if progress.percent() == 34
    ));
    app.update(report(
        1,
        ReportKind::Paused(crate::update::Progress::bytes(20_740_000, 61_000_000)),
    ));
    app.host.starting = false;
    assert_eq!(app.update(Message::Tick), [download(2)]);
    app.update(report(1, ReportKind::Finished(Ok(()))));
    assert!(!app.update.updater.can_restart());
    app.update(report(2, ReportKind::Finished(Ok(()))));
    assert!(app.update.updater.can_restart());

    app.guest = Some(guest::State::new(
        "K7Q2MZ".into(),
        VideoFeed::detached(),
        app.now,
    ));
    app.update(Message::Tick);
    assert_eq!(
        app.update.updater.home_notice(),
        crate::update::HomeNotice::Ready { can_restart: false }
    );
    assert!(
        app.update(Message::Update(updates::Msg::Restart))
            .is_empty()
    );
    app.guest = None;
    app.update(Message::Tick);
    let effects = app.update(Message::Update(updates::Msg::Restart));
    assert_eq!(
        effects.last(),
        Some(&Effect::UpdateCommand(Command::Restart))
    );
}

#[test]
fn auto_off_leaves_only_the_notice() {
    if crate::update::disabled_by_env() {
        return;
    }
    let mut app = zip_app();
    let release = zip_release();
    found(&mut app, &release);
    let effects = app.update(Message::Update(updates::Msg::Auto(false)));
    assert!(!app.settings.updates.auto);
    assert!(effects.contains(&Effect::UpdateCommand(Command::Pause)));
    assert!(effects.contains(&Effect::UpdateCommand(Command::Discard)));
    assert_eq!(
        app.update.updater.home_notice(),
        crate::update::HomeNotice::Available
    );
    let effects = found(&mut app, &release);
    assert!(
        !effects
            .iter()
            .any(|e| matches!(e, Effect::UpdateCommand(Command::Download { .. })))
    );
    app.update(Message::Update(updates::Msg::Auto(true)));
    let effects = app.update(Message::Settings(settings_screen::Msg::UpdateChecks(false)));
    assert!(effects.contains(&Effect::UpdateCommand(Command::Discard)));
    assert_eq!(app.update.updater.release(), None);
    assert_eq!(
        app.update.updater.home_notice(),
        crate::update::HomeNotice::None
    );
}

#[test]
fn protocol_rejection_explains_who_is_behind() {
    let mut app = zip_app();
    let effects = app.update(Message::Event(Event::ProtocolRejected));
    let [Effect::ProbeProtocol { url, .. }] = effects.as_slice() else {
        panic!("{effects:?}");
    };
    assert_eq!(url, &app.account.as_ref().expect("account").server.url);
    assert!(
        app.update(Message::Event(Event::ProtocolRejected))
            .is_empty(),
        "one question at a time"
    );
    let client = coroom_transport::proto::PROTOCOL_VERSION;
    let effects = app.update(Message::Event(Event::ProtocolChecked {
        host: "coroom.example.com".into(),
        result: Ok(client + 1),
    }));
    assert_eq!(
        app.update.protocol,
        Some((
            "coroom.example.com".to_owned(),
            ProtocolGap::ClientOlder {
                server: client + 1,
                client
            }
        ))
    );
    if !crate::update::disabled_by_env() {
        assert_eq!(
            effects,
            [Effect::CheckUpdates],
            "the new version is looked up"
        );
    }
    assert!(
        app.update(Message::Event(Event::ProtocolRejected))
            .is_empty(),
        "one question per streak"
    );
    app.update(Message::Event(Event::UpdateChecked {
        result: Err("no network".to_owned()),
        at: 1_790_000_000,
    }));
    assert!(
        app.update(Message::Event(Event::ProtocolChecked {
            host: "coroom.example.com".into(),
            result: Ok(client + 1),
        }))
        .is_empty(),
        "at most one extra lookup per hour"
    );
    app.update(Message::Event(Event::ServerStatus {
        rtt_ms: Some(10.0),
        online: true,
    }));
    assert_eq!(app.update.protocol, None);
    assert!(matches!(
        app.update(Message::Event(Event::ProtocolRejected))
            .as_slice(),
        [Effect::ProbeProtocol { .. }]
    ));
}

#[test]
fn settings_are_saved_once_after_a_burst_of_changes() {
    let mut app = app();
    assert!(app.settings_changed().is_empty());
    assert!(app.settings_changed().is_empty());
    assert_eq!(app.next_tick(), Some(app.now + SETTINGS_SAVE_DELAY));
    app.now += Duration::from_millis(100);
    assert!(app.update(Message::Tick).is_empty(), "not yet");
    app.now += SETTINGS_SAVE_DELAY;
    assert_eq!(app.update(Message::Tick), [Effect::SaveSettings]);
    assert!(app.update(Message::Tick).is_empty(), "only once");
    app.settings_changed();
    assert_eq!(
        app.update(Message::Shortcut(Shortcut::Quit)),
        [Effect::SaveSettings, Effect::Quit]
    );
}
