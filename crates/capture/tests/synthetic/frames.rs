use std::time::{Duration, Instant};

use coroom_capture::synthetic::SyntheticCapturer;
use coroom_capture::{CaptureOptions, CaptureTarget, Capturer, FramePixels};

#[test]
fn has_a_single_synthetic_target() {
    let capturer = SyntheticCapturer::new(320, 180, 60);
    assert_eq!(
        capturer.targets().unwrap(),
        vec![CaptureTarget::Monitor {
            id: 0,
            name: "Synthetic".into()
        }]
    );
}

#[test]
fn options_change_the_cadence_and_the_size_while_running() {
    let mut capturer = SyntheticCapturer::new(640, 360, 100);
    let target = capturer.targets().unwrap().remove(0);
    capturer.start(&target).unwrap();
    let first = capturer.next_frame().unwrap();
    assert_eq!((first.width, first.height), (640, 360));
    capturer.set_options(CaptureOptions {
        max_fps: 50,
        hdr: false,
        max_size: Some((320, 180)),
    });
    assert_eq!(capturer.period(), Duration::from_millis(20));
    let frame = capturer.next_frame().unwrap();
    assert_eq!((frame.width, frame.height), (320, 180));
    let FramePixels::Bgra { data, stride } = &frame.pixels else {
        panic!("expected BGRA in CPU memory");
    };
    assert_eq!(*stride, 320 * 4);
    assert_eq!(data.len(), 320 * 4 * 180);
    let next = capturer.next_frame().unwrap();
    let gap = next.captured_at - frame.captured_at;
    assert!(next.captured_at > frame.captured_at, "frames in order");
    coroom_testkit::timing_assert!(
        gap >= Duration::from_millis(19),
        "20 ms cadence, got {gap:?}"
    );
    capturer.set_options(CaptureOptions {
        max_fps: 50,
        hdr: false,
        max_size: Some((1920, 1080)),
    });
    let frame = capturer.next_frame().unwrap();
    assert_eq!((frame.width, frame.height), (640, 360));
    capturer.set_options(CaptureOptions {
        max_fps: 50,
        hdr: false,
        max_size: Some((300, 300)),
    });
    let frame = capturer.next_frame().unwrap();
    assert_eq!((frame.width, frame.height), (300, 168));
    capturer.set_options(CaptureOptions::default());
    let frame = capturer.next_frame().unwrap();
    assert_eq!((frame.width, frame.height), (640, 360));
}

#[test]
fn needs_start_before_frames() {
    let mut capturer = SyntheticCapturer::new(64, 64, 60);
    assert!(capturer.next_frame().is_err());
}

#[test]
fn frames_have_the_requested_size_and_cadence() {
    let mut capturer = SyntheticCapturer::new(320, 180, 100);
    let target = capturer.targets().unwrap().remove(0);
    capturer.start(&target).unwrap();
    let first = capturer.next_frame().unwrap();
    let mut last = first.captured_at;
    for id in 1..10 {
        let frame = capturer.next_frame().unwrap();
        assert_eq!(frame.frame_id, id);
        assert_eq!((frame.width, frame.height), (320, 180));
        let FramePixels::Bgra { data, stride } = &frame.pixels else {
            panic!("expected BGRA in CPU memory");
        };
        assert_eq!(*stride, 320 * 4);
        assert_eq!(data.len(), 320 * 4 * 180);
        assert!(frame.captured_at > last, "frames in order");
        let gap = frame.captured_at - last;
        coroom_testkit::timing_assert!(
            gap >= Duration::from_millis(9),
            "10 ms cadence, got {gap:?}"
        );
        last = frame.captured_at;
        assert!(frame.captured_at <= Instant::now());
    }
    assert!(
        last - first.captured_at >= capturer.period() * 8,
        "10 ms cadence: 9 frames in {:?}",
        last - first.captured_at
    );
    capturer.stop();
    assert!(capturer.next_frame().is_err());
}
