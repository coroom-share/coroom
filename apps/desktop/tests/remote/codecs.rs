use super::*;

pub(crate) fn av1_and_h264() -> EncoderSet {
    EncoderSet::new([
        (Codec::Av1, Backend::Software),
        (Codec::H264, Backend::Software),
    ])
}

pub(crate) fn av1_decoders() -> DecoderSet {
    DecoderSet::new([
        (Codec::Av1, DecoderBackend::Software),
        (Codec::H264, DecoderBackend::Software),
    ])
}

pub(crate) fn wait_for_video(session: &RemoteSession, prefix: &str, limit: Duration) {
    wait_until(&format!("video in {prefix}"), limit, || {
        assert!(!session.is_finished(), "{:?}", session.end_reason());
        session
            .summary()
            .video
            .is_some_and(|video| video.starts_with(prefix))
    });
}

#[test]
pub(crate) fn f_codec_negotiation_follows_what_the_guest_decodes() {
    const NEGOTIATED_FRAMES: u64 = 60;
    let _serial = serial();
    let server = TestServer::start();

    let host = host_with(server.config(), av1_and_h264());
    let code = room_code(&host);
    let guest = guest(server.config(), &code, Some(NEGOTIATED_FRAMES));
    let (summary, _guest, host) = finish(guest, host);
    println!("{summary}");
    assert!(summary.frames_presented >= NEGOTIATED_FRAMES, "{summary}");
    assert_eq!(
        summary.video.as_deref(),
        Some("H.264 · decoded by OpenH264"),
        "{summary}"
    );
    assert_eq!(host.summary().video.as_deref(), Some("H.264 · OpenH264"));

    let host = host_with(server.config(), av1_and_h264());
    let code = room_code(&host);
    let guest = guest_with(
        server.config(),
        &code,
        Some(NEGOTIATED_FRAMES),
        av1_decoders(),
        Box::new(NullSink),
    );
    let (summary, _guest, host) = finish(guest, host);
    println!("{summary}");
    assert!(summary.frames_presented >= NEGOTIATED_FRAMES, "{summary}");
    timing_assert!(
        delivered(&summary) >= 0.95,
        "AV1: {:.1} % presented (bound 95 %)",
        delivered(&summary) * 100.0
    );
    assert_eq!(
        summary.video.as_deref(),
        Some("AV1 · decoded by dav1d"),
        "{summary}"
    );
    assert_eq!(host.summary().video.as_deref(), Some("AV1 · SVT-AV1"));
    drop(server);
}

#[test]
pub(crate) fn f_a_guest_without_av1_downgrades_the_room_to_h264() {
    let _serial = serial();
    let server = TestServer::start();
    let mut host = host_with(server.config(), av1_and_h264());
    let code = room_code(&host);
    let mut first = guest_with(
        server.config(),
        &code,
        None,
        av1_decoders(),
        Box::new(NullSink),
    );
    wait_for_video(&first, "AV1", Duration::from_secs(20));
    wait_until("AV1 frames", Duration::from_secs(20), || {
        first.summary().frames_presented >= 20
    });

    let mut second = guest(server.config(), &code, None);
    wait_for_video(&second, "H.264", Duration::from_secs(20));
    wait_for_video(&first, "H.264", Duration::from_secs(20));
    assert_eq!(host.summary().video.as_deref(), Some("H.264 · OpenH264"));
    let before = (
        first.summary().frames_presented,
        second.summary().frames_presented,
    );
    wait_until("H.264 frames on both", Duration::from_secs(20), || {
        first.summary().frames_presented >= before.0 + 30
            && second.summary().frames_presented >= before.1 + 30
    });
    assert_eq!(first.end_reason(), None);
    assert_eq!(second.end_reason(), None);
    second.close();
    first.close();
    host.close();
    drop(server);
}
