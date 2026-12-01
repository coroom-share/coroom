use super::*;

pub(crate) fn game_audio_sent(host: &RemoteSession) -> u64 {
    host.summary()
        .audio
        .and_then(|audio| {
            audio
                .track(coroom_session::latency::AudioTrack::Game)
                .map(|game| game.counters.sent)
        })
        .unwrap_or(0)
}

#[test]
pub(crate) fn s_game_audio_only_flows_while_sharing() {
    use coroom_session::audio::synthetic::ToneSource;
    use coroom_session::capture::idle::IdleCapturer;
    use coroom_session::remote::HostAudio;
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
    )
    .with_host_audio(HostAudio {
        game: Some(Box::new(ToneSource::new(440.0, 2))),
        game_bitrate: 0,
        frame_ms: 10,
        voice: None,
        speaker: None,
    });
    host.start().expect("host start");
    let code = room_code(&host);
    let mut first = guest(server.config(), &code, None);
    let events = first.events();
    assert!(!wait_sharing(&events), "the room opened without sharing");
    wait_until("the connected guest", Duration::from_secs(15), || {
        host.guests().iter().any(|g| g.path.is_some())
    });
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(
        game_audio_sent(&host),
        0,
        "without sharing the game does not go out"
    );
    host.switch_capture(Box::new(SyntheticCapturer::new(640, 360, FPS)), None)
        .expect("share");
    assert!(wait_sharing(&events), "now sharing");
    wait_until("the game audio", Duration::from_secs(20), || {
        game_audio_sent(&host) > 50
    });
    host.switch_capture(Box::new(IdleCapturer::new()), None)
        .expect("stop sharing");
    assert!(!wait_sharing(&events), "no longer sharing");
    let stopped = game_audio_sent(&host);
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(game_audio_sent(&host), stopped, "not one more frame");
    first.close();
    host.close();
    drop(server);
}
