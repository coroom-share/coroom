use super::*;

#[test]
pub(crate) fn j_a_guest_reconnects_and_keeps_presenting() {
    let _serial = serial();
    let server = TestServer::start();
    let mut host = host(server.config());
    let code = room_code(&host);
    let mut guest = guest(server.config(), &code, None);
    let events = guest.events();
    wait_until("30 frames", Duration::from_secs(20), || {
        assert!(!guest.is_finished(), "{:?}", guest.end_reason());
        guest.summary().frames_presented >= 30
    });
    let mut estimate = None;
    let deadline = Instant::now() + Duration::from_secs(30);
    while estimate.is_none() && Instant::now() < deadline {
        if let Ok(SessionEvent::QualityEstimate { rtt_ms, level }) =
            events.recv_timeout(Duration::from_millis(100))
        {
            estimate = Some((rtt_ms, level));
        }
        assert!(!guest.is_finished(), "{:?}", guest.end_reason());
    }
    let (rtt_ms, level) = estimate.expect("quality estimate with the video running");
    assert!(rtt_ms.is_finite() && rtt_ms >= 0.0, "{rtt_ms}");
    assert_eq!(level, QualityLevel::from_rtt_ms(rtt_ms));

    guest.reconnect().expect("reconnect");
    let mut attempts = Vec::new();
    let mut path = None;
    let deadline = Instant::now() + Duration::from_secs(30);
    while path.is_none() && Instant::now() < deadline {
        match events.recv_timeout(Duration::from_millis(100)) {
            Ok(SessionEvent::Reconnecting { attempt, of, .. }) => attempts.push((attempt, of)),
            Ok(SessionEvent::Reconnected { path: now }) => path = Some(now),
            _ => assert!(!guest.is_finished(), "{:?}", guest.end_reason()),
        }
    }
    assert_eq!(path, Some(Path::Direct), "intentos: {attempts:?}");
    assert_eq!(attempts.first(), Some(&(1, 5)), "{attempts:?}");

    let before = guest.summary().frames_presented;
    wait_until("frames after reconnecting", Duration::from_secs(20), || {
        assert!(!guest.is_finished(), "{:?}", guest.end_reason());
        guest.summary().frames_presented >= before + 30
    });
    wait_until(
        "a single guest in the room",
        Duration::from_secs(20),
        || host.guests().len() == 1,
    );
    assert_eq!(guest.room_code(), Some(code));
    guest.close();
    host.close();
    drop(server);
}

#[test]
pub(crate) fn l_a_shallow_queue_does_not_start_a_keyframe_storm() {
    let _serial = serial();
    common::load_factor();
    let server = TestServer::start();
    let port = std::net::UdpSocket::bind("127.0.0.1:0")
        .and_then(|socket| socket.local_addr())
        .expect("free port")
        .port();
    let host_addr: SocketAddr = (std::net::Ipv4Addr::LOCALHOST, port).into();
    let proxy = server
        .runtime
        .block_on(UdpLossy::start(
            host_addr,
            LossyConfig {
                loss: 0.0,
                delay: Duration::from_millis(2),
                jitter: Duration::ZERO,
                rate_bps: Some(2_000_000),
                queue_limit: Duration::from_millis(15),
                seed: 7,
                outages: None,
            },
        ))
        .expect("proxy");
    let mut host_config = server.config();
    host_config.bind = Some(host_addr);
    host_config.advertise_candidates = Some(vec![proxy.addr()]);
    let host = host(host_config);
    let code = room_code(&host);
    let mut guest_config = server.config();
    guest_config.advertise_candidates = Some(Vec::new());
    let guest = guest(guest_config, &code, Some(FRAMES));
    let (summary, guest, host) = finish(guest, host);
    let (sent, received) = (host.video_counters(), guest.video_counters());
    println!(
        "{summary}\nproxy: {} forwarded, {} dropped by the queue\nhost {sent:?}\nguest {received:?}",
        proxy.stats().forwarded(),
        proxy.stats().queue_drops()
    );
    let gap = max_gap(guest.ledger());
    let bound = Duration::from_secs(2).mul_f64(common::load_factor());
    timing_assert!(gap <= bound, "gap of {gap:?} (bound {bound:?})");
    assert!(
        sent.forced_keyframes <= 20,
        "intra storm: {} forced",
        sent.forced_keyframes
    );
    timing_assert!(
        sent.forced_keyframes <= 10,
        "{} forced intra frames (bound 10)",
        sent.forced_keyframes
    );
    drop(server);
}
