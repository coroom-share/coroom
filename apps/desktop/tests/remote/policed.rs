use super::*;

#[test]
pub(crate) fn s_a_policed_link_settles_within_five_seconds() {
    let _serial = serial();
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
                delay: Duration::from_millis(5),
                jitter: Duration::from_millis(1),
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
    let mut host = RemoteSession::host(
        host_config.identity,
        host_config.config,
        Box::new(NoisyCapturer::new(SyntheticCapturer::new(640, 360, FPS))),
        EncoderSet::openh264(),
        LoopbackConfig {
            bitrate_kbps: 20_000,
            ..video(None)
        },
        Arc::new(LatencyLedger::new()),
    );
    host.start().expect("host start");
    let code = room_code(&host);
    let mut guest_config = server.config();
    guest_config.advertise_candidates = Some(Vec::new());
    let mut viewer = guest(guest_config, &code, None);
    wait_until("the first frame", Duration::from_secs(20), || {
        viewer.summary().frames_presented > 0
    });
    let started = Instant::now();
    let mut last_drops = viewer.summary().drops_total;
    let mut seconds = Vec::new();
    let mut presented = Vec::new();
    for second in 1..=8u64 {
        std::thread::sleep(
            (started + Duration::from_secs(second)).saturating_duration_since(Instant::now()),
        );
        let drops = viewer.summary().drops_total;
        let target = host
            .guests()
            .first()
            .and_then(|status| status.target_kbps)
            .unwrap_or(0);
        seconds.push((second, drops - last_drops, target));
        presented.push((second, viewer.summary().frames_presented));
        last_drops = drops;
    }
    println!("second, lost frames, target: {seconds:?}");
    println!("policer: {} dropped", proxy.stats().queue_drops());
    println!("second, presented frames: {presented:?}");
    let after: Vec<_> = seconds.iter().filter(|(second, ..)| *second > 5).collect();
    let at_five = presented
        .iter()
        .find(|(second, _)| *second == 5)
        .map_or(0, |(_, count)| *count);
    let at_end = presented.last().map_or(0, |(_, count)| *count);
    assert!(
        at_end > at_five,
        "nothing is presented after 5 s: {presented:?}"
    );
    assert!(
        seconds
            .last()
            .is_some_and(|(_, _, target)| *target <= 2_000),
        "target above the link at the end: {seconds:?}"
    );
    timing_assert!(
        after.iter().all(|(_, _, target)| *target <= 2_000),
        "target above the link after 5 s: {seconds:?}"
    );
    timing_assert!(
        after.iter().all(|(_, lost, _)| *lost == 0),
        "loss after 5 s: {seconds:?}"
    );
    timing_assert!(
        after
            .windows(2)
            .all(|pair| f64::from(pair[1].2) >= 0.85 * f64::from(pair[0].2)),
        "the target drops in steps after 5 s: {seconds:?}"
    );
    timing_assert!(
        after.iter().all(|(_, _, target)| *target >= 500),
        "target below 500 kbit/s after 5 s: {seconds:?}"
    );
    viewer.close();
    host.close();
    drop(proxy);
    drop(server);
}
