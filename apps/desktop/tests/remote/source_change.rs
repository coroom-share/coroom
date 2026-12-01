use super::*;

pub(crate) struct SizeSink(Arc<Mutex<Vec<(u32, u32)>>>);

impl FrameSink for SizeSink {
    fn present(&mut self, frame: DecodedFrame) -> Result<(), SinkError> {
        self.0
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .push((frame.frame.width, frame.frame.height));
        Ok(())
    }
}

#[test]
pub(crate) fn m_the_host_changes_source_codec_and_quality_while_open() {
    let _serial = serial();
    let server = TestServer::start();
    let mut host = host_with(server.config(), av1_and_h264());
    let code = room_code(&host);
    let sizes = Arc::new(Mutex::new(Vec::new()));
    let mut guest = guest_with(
        server.config(),
        &code,
        None,
        av1_decoders(),
        Box::new(SizeSink(Arc::clone(&sizes))),
    );
    wait_for_video(&guest, "AV1", Duration::from_secs(20));
    let presented = |sizes: &Arc<Mutex<Vec<(u32, u32)>>>, size: (u32, u32)| {
        sizes
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .iter()
            .filter(|seen| **seen == size)
            .count()
    };
    wait_until("frames of 640×360", Duration::from_secs(20), || {
        presented(&sizes, (640, 360)) >= 20
    });

    host.switch_capture(Box::new(SyntheticCapturer::new(320, 180, FPS)), None)
        .expect("source change");
    wait_until("frames of 320×180", Duration::from_secs(20), || {
        assert!(!guest.is_finished(), "{:?}", guest.end_reason());
        presented(&sizes, (320, 180)) >= 20
    });

    host.set_video(coroom_session::remote::VideoChange {
        encoders: Some(EncoderSet::openh264()),
        ..Default::default()
    })
    .expect("codec change");
    wait_for_video(&guest, "H.264", Duration::from_secs(20));
    let before = guest.summary().frames_presented;
    wait_until("H.264 frames", Duration::from_secs(20), || {
        guest.summary().frames_presented >= before + 20
    });
    assert_eq!(host.summary().video.as_deref(), Some("H.264 · OpenH264"));

    host.set_video(coroom_session::remote::VideoChange {
        max_kbps: Some(300),
        ..Default::default()
    })
    .expect("bitrate change");
    wait_until("target ≤ 300 kbit/s", Duration::from_secs(20), || {
        host.guests()
            .iter()
            .all(|status| status.target_kbps.is_some_and(|kbps| kbps <= 300))
    });
    let before = guest.summary().frames_presented;
    wait_until(
        "frames with the new bitrate",
        Duration::from_secs(20),
        || guest.summary().frames_presented >= before + 20,
    );
    assert_eq!(guest.end_reason(), None);
    assert_eq!(host.end_reason(), None);
    guest.close();
    host.close();
    drop(server);
}
