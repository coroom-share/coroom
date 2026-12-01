use super::*;

#[test]
pub(crate) fn n_video_recovers_within_half_a_second_after_each_outage() {
    const OUTAGE: Duration = Duration::from_millis(600);
    const RECOVERY: Duration = Duration::from_millis(500);
    let _serial = serial();
    common::load_factor();
    let server = TestServer::start();
    let port = std::net::UdpSocket::bind("127.0.0.1:0")
        .and_then(|socket| socket.local_addr())
        .expect("free port")
        .port();
    let host_addr: SocketAddr = (std::net::Ipv4Addr::LOCALHOST, port).into();
    let proxy_started = Instant::now();
    let proxy = server
        .runtime
        .block_on(UdpLossy::start(
            host_addr,
            LossyConfig {
                loss: 0.01,
                delay: Duration::from_millis(3),
                jitter: Duration::from_millis(2),
                rate_bps: None,
                queue_limit: Duration::from_millis(200),
                seed: 11,
                outages: Some(coroom_transport::lossy::Outages {
                    period: Duration::from_secs(3),
                    length: OUTAGE,
                }),
            },
        ))
        .expect("proxy");
    let mut host_config = server.config();
    host_config.bind = Some(host_addr);
    host_config.advertise_candidates = Some(vec![proxy.addr()]);
    let mut host = RemoteSession::host(
        host_config.identity,
        host_config.config,
        Box::new(NoisyCapturer::new(SyntheticCapturer::new(1280, 720, FPS))),
        EncoderSet::openh264(),
        LoopbackConfig {
            width: 1280,
            height: 720,
            bitrate_kbps: 10_000,
            ..video(None)
        },
        Arc::new(LatencyLedger::new()),
    );
    host.start().expect("host start");
    let code = room_code(&host);
    let mut guest_config = server.config();
    guest_config.advertise_candidates = Some(Vec::new());
    let guest = guest(guest_config, &code, Some(180));
    let ledger = Arc::clone(guest.ledger());
    let (summary, _guest, _host) = finish(guest, host);
    let gap = max_gap(&ledger);
    let mut timelines = ledger.timelines();
    timelines.retain(|t| t.at(Stage::Presented).is_some());
    timelines.sort_by_key(|t| t.at(Stage::Presented));
    for pair in timelines.windows(2) {
        let (a, b) = (&pair[0], &pair[1]);
        let (Some(pa), Some(pb)) = (a.at(Stage::Presented), b.at(Stage::Presented)) else {
            continue;
        };
        if pb - pa > Duration::from_millis(300) {
            let rel = |at: Instant| at.saturating_duration_since(proxy_started).as_millis();
            println!(
                "gap {:?}: from {} ms to {} ms (since the proxy); after: capture {} ms, received {} ms",
                pb - pa,
                rel(pa),
                rel(pb),
                b.at(Stage::Captured).map_or(0, rel),
                b.at(Stage::Received).map_or(0, rel),
            );
        }
    }
    println!(
        "{summary}\nlargest gap {gap:?}; proxy: {} forwarded, {} lost",
        proxy.stats().forwarded(),
        proxy.stats().dropped()
    );
    let last = timelines
        .last()
        .and_then(|t| t.at(Stage::Presented))
        .expect("presented frames");
    let since_proxy = last.saturating_duration_since(proxy_started);
    let crossed = (1..)
        .take_while(|k| Duration::from_secs(3) * *k + OUTAGE < since_proxy)
        .count();
    println!("last frame {since_proxy:?} after the proxy: {crossed} outages crossed");
    assert!(
        crossed >= 2,
        "the video came back by itself after {crossed} outages (last frame at {since_proxy:?})"
    );
    assert!(proxy.stats().dropped() > 0, "the proxy cut the link");
    timing_assert!(
        gap <= OUTAGE + RECOVERY,
        "the video took {:?} to come back after an outage of {OUTAGE:?} (bound {RECOVERY:?})",
        gap.saturating_sub(OUTAGE)
    );
    drop(server);
}
