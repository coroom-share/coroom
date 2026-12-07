use super::*;

pub(crate) fn print_gaps(ledger: &LatencyLedger, over: Duration) {
    let mut timelines = ledger.timelines();
    timelines.retain(|t| t.at(Stage::Presented).is_some());
    timelines.sort_by_key(|t| t.at(Stage::Presented));
    for pair in timelines.windows(2) {
        let (Some(before), Some(after)) =
            (pair[0].at(Stage::Presented), pair[1].at(Stage::Presented))
        else {
            continue;
        };
        if after - before <= over {
            continue;
        }
        let since = |stage: Stage| {
            pair[1]
                .at(stage)
                .map(|at| at.saturating_duration_since(before))
        };
        println!(
            "gap {:?}: the next one was captured {:?}, received {:?} and decoded {:?} after the previous presented one",
            after - before,
            since(Stage::Captured),
            since(Stage::Received),
            since(Stage::Decoded),
        );
        let (first, last) = (pair[0].frame_id, pair[1].frame_id);
        for timeline in ledger.timelines() {
            if timeline.frame_id <= first || timeline.frame_id >= last {
                continue;
            }
            let marks: Vec<String> = Stage::ALL
                .iter()
                .map(|&stage| match timeline.at(stage) {
                    Some(at) if at >= before => format!("{}+{:?}", stage.label(), at - before),
                    Some(at) => format!("{}-{:?}", stage.label(), before - at),
                    None => format!("{}:-", stage.label()),
                })
                .collect();
            println!("  intermedio {}: {}", timeline.frame_id, marks.join(" "));
        }
        println!("  ids {first} → {last}");
    }
}

pub(crate) fn max_gap(ledger: &LatencyLedger) -> Duration {
    let mut presented: Vec<Instant> = ledger
        .timelines()
        .iter()
        .filter_map(|timeline| timeline.at(Stage::Presented))
        .collect();
    presented.sort_unstable();
    presented
        .windows(2)
        .map(|pair| {
            let stalled = common::stalled_between(pair[0], pair[1]);
            if !stalled.is_zero() && pair[1] - pair[0] > Duration::from_millis(100) {
                println!(
                    "gap of {:?} with the machine stalled {stalled:?}",
                    pair[1] - pair[0]
                );
            }
            (pair[1] - pair[0]).saturating_sub(stalled)
        })
        .max()
        .unwrap_or_default()
}

pub(crate) fn complete_presented(ledger: &LatencyLedger) -> (usize, usize) {
    let timelines = ledger.timelines();
    let presented: Vec<_> = timelines
        .iter()
        .filter(|timeline| timeline.at(Stage::Presented).is_some())
        .collect();
    let complete = presented.iter().filter(|t| t.is_complete()).count();
    (complete, presented.len())
}

pub(crate) fn check_delivery(summary: &LatencySummary, guest: &RemoteSession, path: Path) {
    println!("{summary}");
    assert!(summary.frames_presented >= FRAMES, "{summary}");
    let ratio = delivered(summary);
    assert!(
        ratio > 0.5,
        "only {:.1} % was presented\n{summary}",
        ratio * 100.0
    );
    timing_assert!(
        ratio >= 0.98,
        "{:.1} % presented (bound 98 %)",
        ratio * 100.0
    );
    let link = summary.link.as_ref().expect("link summary");
    assert_eq!(link.path, path.to_string());
    assert!(link.sframe);
    assert!(link.epoch >= 1, "{link:?}");
    assert!(link.target_kbps > 0, "{link:?}");
    let (complete, presented) = complete_presented(guest.ledger());
    assert!(
        complete > 0,
        "no presented frame with the eight stages (of {presented})"
    );
    timing_assert!(
        complete * 100 >= presented * 95,
        "{complete} of {presented} presented with the eight stages (bound 95 %)"
    );
    for span in &summary.spans {
        assert!(span.samples > 0, "stage without samples: {span:?}");
        timing_assert!(
            span.samples as u64 >= FRAMES * 9 / 10,
            "{} samples of {FRAMES} (bound 90 %): {span:?}",
            span.samples
        );
    }
}

pub(crate) fn check_identities(host: &RemoteSession, guest: &RemoteSession) {
    let guests = host.guests();
    assert_eq!(guests.len(), 1, "{guests:?}");
    let status = &guests[0];
    let link = guest.link().expect("link");
    assert_eq!(status.safety_number.to_string(), link.safety_number);
    assert_eq!(status.fingerprint, guest.fingerprint());
    assert_eq!(link.peer_fingerprint, host.fingerprint());
    wait_until("the input key", Duration::from_secs(20), || {
        host.input_key_check(status.guest.0).is_some() && guest.input_key_check(0).is_some()
    });
    assert_eq!(
        host.input_key_check(status.guest.0),
        guest.input_key_check(0),
        "the HPKE pairwise secret matches"
    );
}

#[test]
pub(crate) fn a_direct_session_presents_every_frame() {
    let _serial = serial();
    let server = TestServer::start();
    let host = host(server.config());
    let code = room_code(&host);
    let guest = guest(server.config(), &code, Some(FRAMES));
    wait_until("the connection", Duration::from_secs(15), || {
        guest.state() == SessionState::Active || guest.is_finished()
    });
    check_identities(&host, &guest);
    let host_view = host.guests();
    let (summary, guest, host) = finish(guest, host);
    check_delivery(&summary, &guest, Path::Direct);
    assert_eq!(Some(host_view[0].leaf), guest.own_leaf());
    assert_eq!(host.state(), SessionState::Closed);
    drop(server);
}

#[test]
pub(crate) fn b_force_relay_session_presents_every_frame() {
    let _serial = serial();
    let server = TestServer::start();
    let host = host(server.config());
    let code = room_code(&host);
    let mut config = server.config();
    config.force_relay = true;
    let guest = guest(config, &code, Some(FRAMES));
    wait_until("the relay connection", Duration::from_secs(15), || {
        host.guests()
            .first()
            .is_some_and(|status| status.path == Some(Path::Relayed))
    });
    let (summary, guest, _host) = finish(guest, host);
    check_delivery(&summary, &guest, Path::Relayed);
    drop(server);
}

#[test]
pub(crate) fn b_a_room_mixes_direct_and_relayed_guests() {
    let _serial = serial();
    let server = TestServer::start();
    let host = host(server.config());
    let code = room_code(&host);
    let direct = guest(server.config(), &code, Some(FRAMES));
    let mut config = server.config();
    config.force_relay = true;
    let relayed = guest(config, &code, Some(FRAMES));
    wait_until("both paths", Duration::from_secs(20), || {
        let paths: Vec<Option<Path>> = host.guests().iter().map(|status| status.path).collect();
        paths.contains(&Some(Path::Direct)) && paths.contains(&Some(Path::Relayed))
    });
    let finished = relayed.wait(SESSION_LIMIT);
    assert!(finished, "the relay guest did not finish in time");
    let relayed_summary = relayed.summary();
    let (summary, direct, _host) = finish(direct, host);
    check_delivery(&summary, &direct, Path::Direct);
    check_delivery(&relayed_summary, &relayed, Path::Relayed);
    drop(server);
}
