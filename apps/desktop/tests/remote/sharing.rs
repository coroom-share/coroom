use super::*;

pub(crate) fn wait_steady(what: &str, mut value: impl FnMut() -> u64) -> u64 {
    const QUIET: Duration = Duration::from_millis(300);
    let deadline = Instant::now() + Duration::from_secs(20);
    let mut last = value();
    let mut since = Instant::now();
    loop {
        std::thread::sleep(Duration::from_millis(20));
        let now = value();
        if now != last {
            (last, since) = (now, Instant::now());
        } else if since.elapsed() >= QUIET {
            return last;
        }
        assert!(Instant::now() < deadline, "{what} keeps changing");
    }
}

pub(crate) fn wait_sharing(events: &crossbeam_channel::Receiver<SessionEvent>) -> bool {
    let deadline = Instant::now() + Duration::from_secs(15);
    while Instant::now() < deadline {
        if let Ok(SessionEvent::Sharing(active)) = events.recv_timeout(Duration::from_millis(100)) {
            return active;
        }
    }
    panic!("whether the host shares something did not arrive");
}

#[test]
pub(crate) fn q_a_room_without_sharing_and_stopping_sharing() {
    use coroom_session::capture::idle::IdleCapturer;
    let _serial = serial();
    let server = TestServer::start();
    let account = server.config();
    let mut host = RemoteSession::host(
        account.identity,
        account.config,
        Box::new(IdleCapturer::new()),
        EncoderSet::openh264(),
        video(None),
        Arc::new(LatencyLedger::new()),
    );
    host.start().expect("host start");
    let code = room_code(&host);
    let mut first = guest(server.config(), &code, None);
    let events = first.events();
    assert!(!wait_sharing(&events), "the room opened without sharing");
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(first.summary().frames_presented, 0, "no video");
    assert_eq!(host.video_counters().encoded, 0, "nothing to encode");
    host.switch_capture(Box::new(SyntheticCapturer::new(640, 360, FPS)), None)
        .expect("share");
    assert!(wait_sharing(&events), "now sharing");
    wait_until("the video", Duration::from_secs(20), || {
        first.summary().frames_presented >= FPS.into()
    });
    host.switch_capture(Box::new(IdleCapturer::new()), None)
        .expect("stop sharing");
    assert!(!wait_sharing(&events), "no longer sharing");
    let encoded = wait_steady("the encoded count", || host.video_counters().encoded);
    let mut late = guest(server.config(), &code, None);
    let late_events = late.events();
    assert!(
        !wait_sharing(&late_events),
        "the newcomer knows nobody shares"
    );
    std::thread::sleep(Duration::from_secs(1));
    println!(
        "host: {:?}; the late one presented {}",
        host.video_counters(),
        late.summary().frames_presented
    );
    assert_eq!(
        late.summary().frames_presented,
        0,
        "not even the last frame"
    );
    assert_eq!(
        host.video_counters().encoded,
        encoded,
        "nothing is encoded either"
    );
    late.close();
    first.close();
    host.close();
    drop(server);
}
