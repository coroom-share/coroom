use super::*;

pub(crate) fn encoder_kbps(guest: &RemoteSession) -> u32 {
    guest.link().map_or(0, |link| link.target_kbps)
}

#[test]
pub(crate) fn t_a_guest_with_the_video_off_does_not_hold_back_the_room() {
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
                seed: 11,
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
    let mut slow_config = server.config();
    slow_config.advertise_candidates = Some(Vec::new());
    let slow_user = slow_config.user;
    let mut slow = guest(slow_config, &code, None);
    let mut fast_config = server.config();
    fast_config.force_relay = true;
    let mut fast = guest(fast_config, &code, None);
    wait_until("the video on both", Duration::from_secs(20), || {
        fast.summary().frames_presented > 0 && slow.summary().frames_presented > 0
    });
    let mut held = Vec::new();
    wait_until(
        "the video slowed down by the slow one",
        Duration::from_secs(20),
        || {
            let kbps = encoder_kbps(&fast);
            held.push(kbps);
            kbps > 0 && kbps <= 2_000
        },
    );
    slow.set_video_paused(true).expect("turn the video off");
    wait_until("the host sees it off", Duration::from_secs(10), || {
        host_sees_paused(&host, slow_user, true)
    });
    let paused = Instant::now();
    let mut freed = Vec::new();
    let deadline = paused + Duration::from_secs(30);
    let took = loop {
        let kbps = encoder_kbps(&fast);
        let targets: Vec<(u64, Option<u32>)> = host
            .guests()
            .iter()
            .map(|status| (status.user, status.target_kbps))
            .collect();
        freed.push((paused.elapsed().as_millis(), kbps, targets));
        if kbps > 4_000 {
            break paused.elapsed();
        }
        assert!(
            Instant::now() < deadline,
            "the video keeps the slow one's pace (slowed: {:?}): {freed:?}",
            held.last()
        );
        std::thread::sleep(Duration::from_millis(500));
    };
    println!(
        "slowed: {:?} kbit/s; free after {took:?}: {freed:?}",
        held.last()
    );
    timing_assert!(
        took < Duration::from_secs(5),
        "the video took {took:?} to stop going at the slow one's pace"
    );
    fast.close();
    slow.close();
    host.close();
    drop(proxy);
    drop(server);
}
