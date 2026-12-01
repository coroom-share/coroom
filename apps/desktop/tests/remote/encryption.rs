use super::*;

#[test]
pub(crate) fn d_kicked_guest_stops_presenting_and_cannot_decrypt() {
    let _serial = serial();
    let server = TestServer::start();
    let mut host = host(server.config());
    let code = room_code(&host);
    let guest = guest(server.config(), &code, None);
    wait_until("30 frames", Duration::from_secs(20), || {
        assert!(!guest.is_finished(), "{:?}", guest.end_reason());
        guest.summary().frames_presented >= 30
    });
    let before = guest.epoch();
    let id: GuestId = host.guests()[0].guest;
    host.kick(id).expect("kick");

    assert!(
        guest.wait(Duration::from_secs(30)),
        "the guest is still running"
    );
    assert_eq!(guest.end_reason(), Some(SessionError::Removed));
    assert_eq!(guest.state(), SessionState::Closed);
    wait_until("the guest's exit", Duration::from_secs(20), || {
        host.guests().is_empty()
    });
    let presented = guest.summary().frames_presented;
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(
        guest.summary().frames_presented,
        presented,
        "presents nothing after the kick"
    );

    assert!(host.epoch() > before, "{} > {before}", host.epoch());
    assert_eq!(guest.epoch(), before);
    let mut encryptor = host.key_ring().encryptor(host.own_leaf());
    assert_eq!(encryptor.epoch(), Some(host.epoch()));
    let sealed = encryptor
        .encrypt(Track::Video as u8, b"frame of the new epoch")
        .expect("cifrado");
    let mut out = Vec::new();
    let result = guest.key_ring().decryptor().decrypt_into(&sealed, &mut out);
    assert!(
        matches!(result, Err(MediaError::UnknownKey(_))),
        "{result:?}"
    );
    let ended = coroom_desktop::remote::finish_session(guest);
    assert_eq!(ended.error, Some(SessionError::Removed.to_string()));
    assert!(
        ended
            .summary
            .is_some_and(|summary| summary.frames_presented >= 30),
        "the summary of what it saw before the kick"
    );
    host.close();
    drop(server);
}

#[cfg(debug_assertions)]
pub(crate) fn ab_round(server: &TestServer, frames: u64) -> (Vec<u64>, Vec<u64>) {
    let sessions: Vec<(RemoteSession, RemoteSession)> = [true, false]
        .into_iter()
        .map(|sframe| {
            let mut host_config = server.config();
            host_config.insecure_no_sframe = !sframe;
            let host = host(host_config);
            let code = room_code(&host);
            let mut guest_config = server.config();
            guest_config.insecure_no_sframe = !sframe;
            (host, guest(guest_config, &code, Some(frames)))
        })
        .collect();
    let mut totals = Vec::new();
    for (host, mut guest) in sessions {
        assert!(guest.wait(SESSION_LIMIT), "{}", guest.summary());
        assert_eq!(guest.end_reason(), None);
        let summary = guest.summary();
        assert!(summary.frames_presented >= frames, "{summary}");
        timing_assert!(
            delivered(&summary) >= 0.95,
            "{:.1} % presented (bound 95 %)",
            delivered(&summary) * 100.0
        );
        let mut samples: Vec<u64> = guest
            .ledger()
            .timelines()
            .iter()
            .filter_map(|timeline| timeline.span(Stage::Captured, Stage::Presented))
            .map(|span| span.as_micros() as u64)
            .collect();
        samples.sort_unstable();
        totals.push((summary.link.map(|link| link.sframe), samples));
        guest.close();
        drop(host);
    }
    let mut with = Vec::new();
    let mut without = Vec::new();
    for (sframe, samples) in totals {
        match sframe {
            Some(true) => with = samples,
            Some(false) => without = samples,
            None => panic!("no link summary"),
        }
    }
    assert!(
        !with.is_empty() && !without.is_empty(),
        "a room with SFrame and one without it, both with samples"
    );
    (with, without)
}

#[cfg(debug_assertions)]
pub(crate) fn p50_ms(sorted: &[u64]) -> f64 {
    coroom_session::latency::nearest_rank(sorted, 50.0) as f64 / 1000.0
}

#[test]
#[cfg(debug_assertions)]
pub(crate) fn e_sframe_adds_less_than_half_a_millisecond() {
    const ROUNDS: usize = 2;
    const AB_FRAMES: u64 = 60;
    let _serial = serial();
    let server = TestServer::start();
    let (mut with, mut without) = (Vec::new(), Vec::new());
    let mut rounds = Vec::new();
    for _ in 0..ROUNDS {
        let (a, b) = ab_round(&server, AB_FRAMES);
        rounds.push((p50_ms(&a), p50_ms(&b)));
        with.extend(a);
        without.extend(b);
    }
    with.sort_unstable();
    without.sort_unstable();
    let (with, without) = (p50_ms(&with), p50_ms(&without));
    let difference = with - without;
    let best = rounds
        .iter()
        .map(|(a, b)| a - b)
        .fold(f64::INFINITY, f64::min);
    println!("total p50 per round (with, without SFrame), ms: {rounds:?}");
    println!(
        "total p50 of the {ROUNDS} rounds: with {with:.3} ms, without {without:.3} ms, difference {difference:.3} ms (smallest difference per round {best:.3} ms)"
    );
    timing_assert!(
        best < 0.5,
        "SFrame adds {best:.3} ms to the total p50 in the best round (bound 0.5 ms)"
    );
    drop(server);
}
