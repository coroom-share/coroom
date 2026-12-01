use super::*;

pub(crate) fn game_audio_received(guest: &RemoteSession) -> u64 {
    guest
        .summary()
        .audio
        .and_then(|audio| {
            audio
                .track(coroom_session::latency::AudioTrack::Game)
                .map(|game| game.counters.received)
        })
        .unwrap_or(0)
}

pub(crate) fn host_sees_paused(host: &RemoteSession, user: u64, paused: bool) -> bool {
    host.guests()
        .iter()
        .any(|status| status.user == user && status.video_paused == paused)
}

#[test]
pub(crate) fn t_a_guest_with_the_video_off_hears_the_room_but_gets_no_video() {
    use coroom_session::audio::synthetic::{CaptureSink, ToneSource};
    use coroom_session::remote::{GuestAudio, HostAudio};
    let _serial = serial();
    let server = TestServer::start();
    let account = server.config();
    let mut host = RemoteSession::host(
        account.identity,
        account.config,
        Box::new(SyntheticCapturer::new(640, 360, FPS)),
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
    let watcher_account = server.config();
    let watcher_user = watcher_account.user;
    let mut watcher = guest(watcher_account, &code, None);
    let listener_account = server.config();
    let listener_user = listener_account.user;
    let mut listener = RemoteSession::guest(
        listener_account.identity,
        listener_account.config,
        &code,
        DecoderSet::openh264(),
        Box::new(NullSink),
        None,
        Arc::new(LatencyLedger::new()),
    )
    .with_guest_audio(GuestAudio {
        speaker: Some(Box::new(CaptureSink::new(2))),
        voice: None,
        mute_game: false,
        frame_ms: 10,
    });
    listener.start().expect("guest start");
    wait_until("the video on both", Duration::from_secs(20), || {
        watcher.summary().frames_presented >= u64::from(FPS)
            && listener.summary().frames_presented >= u64::from(FPS)
    });
    assert!(
        host.set_video_paused(true).is_err(),
        "only the guest turns its video off"
    );

    listener.set_video_paused(true).expect("turn the video off");
    assert!(listener.video_paused());
    wait_until("the host sees it off", Duration::from_secs(10), || {
        host_sees_paused(&host, listener_user, true)
    });
    let received = wait_steady("what arrives with the video off", || {
        listener.video_counters().received
    });
    let watched = watcher.summary().frames_presented;
    let heard = game_audio_received(&listener);
    std::thread::sleep(Duration::from_secs(1));
    assert_eq!(
        listener.video_counters().received,
        received,
        "with the video off not a single frame arrives"
    );
    assert!(
        watcher.summary().frames_presented > watched,
        "the other one keeps watching"
    );
    assert!(
        game_audio_received(&listener) > heard,
        "the game audio keeps arriving"
    );

    watcher.set_video_paused(true).expect("turn the video off");
    wait_until("both off", Duration::from_secs(10), || {
        host_sees_paused(&host, watcher_user, true)
    });
    let encoded = wait_steady("the encoded count", || host.video_counters().encoded);
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(
        host.video_counters().encoded,
        encoded,
        "with nobody watching nothing is encoded"
    );

    let watched = watcher.summary().frames_presented;
    watcher.set_video_paused(false).expect("turn the video on");
    wait_until(
        "the image when turning it on",
        Duration::from_secs(20),
        || watcher.summary().frames_presented > watched,
    );

    let forced = host.video_counters().forced_keyframes;
    let presented = listener.summary().frames_presented;
    let resumed = Instant::now();
    listener.set_video_paused(false).expect("turn the video on");
    wait_until(
        "the image when turning it on",
        Duration::from_secs(20),
        || listener.summary().frames_presented > presented,
    );
    let first = resumed.elapsed();
    println!("first frame after turning the video on: {first:?}");
    assert!(
        host.video_counters().forced_keyframes > forced,
        "the host sends an intra when it is turned on"
    );
    assert!(host_sees_paused(&host, listener_user, false));
    timing_assert!(
        first < Duration::from_millis(500),
        "the image took {first:?} to come back"
    );
    listener.close();
    watcher.close();
    host.close();
    drop(server);
}
