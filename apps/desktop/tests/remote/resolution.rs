use super::*;

pub(crate) type Presented = Arc<Mutex<Vec<(Instant, (u32, u32))>>>;

pub(crate) struct TimedSizeSink(Presented);

impl FrameSink for TimedSizeSink {
    fn present(&mut self, frame: DecodedFrame) -> Result<(), SinkError> {
        self.0
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .push((Instant::now(), (frame.frame.width, frame.frame.height)));
        Ok(())
    }
}

pub(crate) fn median_gap(presented: &Presented, size: (u32, u32), last: usize) -> Duration {
    let presented = presented.lock().unwrap_or_else(|p| p.into_inner());
    let at: Vec<Instant> = presented
        .iter()
        .filter(|(_, seen)| *seen == size)
        .map(|(at, _)| *at)
        .collect();
    let at = &at[at.len().saturating_sub(last)..];
    let mut gaps: Vec<Duration> = at.windows(2).map(|w| w[1] - w[0]).collect();
    assert!(gaps.len() >= 2, "frames of {size:?} are needed");
    gaps.sort();
    gaps[gaps.len() / 2]
}

#[test]
pub(crate) fn p_the_host_changes_resolution_and_fps_while_open() {
    let _serial = serial();
    let server = TestServer::start();
    let mut host = host(server.config());
    let code = room_code(&host);
    let presented: Presented = Arc::default();
    let mut guest = guest_with(
        server.config(),
        &code,
        None,
        DecoderSet::openh264(),
        Box::new(TimedSizeSink(Arc::clone(&presented))),
    );
    wait_for_video(&guest, "H.264", Duration::from_secs(20));
    let count = |size: (u32, u32)| {
        presented
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .iter()
            .filter(|(_, seen)| *seen == size)
            .count()
    };
    wait_until("frames of 640×360", Duration::from_secs(20), || {
        count((640, 360)) >= 30
    });
    let gap = median_gap(&presented, (640, 360), 20);
    timing_assert!(
        (Duration::from_millis(25)..=Duration::from_millis(45)).contains(&gap),
        "at 30 fps the median between frames is about 33 ms, not {gap:?}"
    );

    host.set_video(coroom_session::remote::VideoChange {
        max_size: Some((320, 180)),
        fps: Some(FPS / 2),
        ..Default::default()
    })
    .expect("resolution and fps change");
    wait_until("frames of 320×180", Duration::from_secs(20), || {
        assert!(!guest.is_finished(), "{:?}", guest.end_reason());
        count((320, 180)) >= 25
    });
    let gap = median_gap(&presented, (320, 180), 15);
    timing_assert!(
        (Duration::from_millis(50)..=Duration::from_millis(90)).contains(&gap),
        "at 15 fps the median between frames is about 67 ms, not {gap:?}"
    );
    assert_eq!(host.summary().video.as_deref(), Some("H.264 · OpenH264"));

    let before = count((640, 360));
    host.set_video(coroom_session::remote::VideoChange {
        max_size: Some((640, 360)),
        fps: Some(FPS),
        ..Default::default()
    })
    .expect("back to the previous resolution and fps");
    wait_until("frames of 640×360 again", Duration::from_secs(20), || {
        assert!(!guest.is_finished(), "{:?}", guest.end_reason());
        count((640, 360)) >= before + 25
    });
    let gap = median_gap(&presented, (640, 360), 15);
    timing_assert!(
        (Duration::from_millis(25)..=Duration::from_millis(45)).contains(&gap),
        "back at 30 fps: about 33 ms, not {gap:?}"
    );
    let before = count((320, 180));
    host.set_video(coroom_session::remote::VideoChange {
        max_size: Some((321, 181)),
        ..Default::default()
    })
    .expect("an odd cap is rounded, not refused");
    wait_until(
        "the guest sees the odd cap rounded to 320×180",
        Duration::from_secs(20),
        || count((320, 180)) > before,
    );
    assert!(
        host.set_video(coroom_session::remote::VideoChange {
            max_size: Some((0, 180)),
            ..Default::default()
        })
        .is_err()
    );
    assert_eq!(guest.end_reason(), None);
    assert_eq!(host.end_reason(), None);
    guest.close();
    host.close();
    drop(server);
}
