use super::*;
use std::sync::atomic::AtomicUsize;

fn frame(id: u64) -> PresentFrame {
    PresentFrame {
        frame_id: id,
        width: 2,
        height: 2,
        image: PresentImage::I420 {
            y: vec![16; 4],
            u: vec![128],
            v: vec![128],
            y_stride: 2,
            uv_stride: 1,
        },
        color: coroom_render::ColorInfo::SDR,
    }
}

#[test]
fn without_a_compositor_the_present_thread_waits_until_the_window_shows_the_frame() {
    let wakes = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&wakes);
    let feed = VideoFeed::new(
        None,
        Arc::new(move || {
            counter.fetch_add(1, Ordering::SeqCst);
        }),
        None,
    );
    assert!(!feed.is_composited());
    assert!(!feed.push_and_wait(frame(1), None, None, Duration::from_millis(20)));
    assert_eq!(wakes.load(Ordering::SeqCst), 1);
    assert!(feed.has_frame());
    assert_eq!(feed.frame_size(), Some((2, 2)));
    let shower = Arc::clone(&feed);
    let window = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(20));
        shower.lock().uploaded = Some(2);
        shower.commit_shown();
    });
    assert!(feed.push_and_wait(frame(2), None, None, Duration::from_secs(20)));
    window.join().expect("thread");
    feed.close();
    assert!(!feed.push_and_wait(frame(3), None, None, Duration::from_secs(5)));
}

#[test]
fn the_sink_reports_whether_the_frame_reached_the_screen() {
    let feed = VideoFeed::detached();
    let mut sink = FeedSink::new(Arc::clone(&feed));
    assert!(
        sink.pump.is_none(),
        "without a compositor there is no cursor thread"
    );
    assert!(sink.cursor_sink().is_none());
    assert!(
        sink.shown(),
        "before the first frame there is nothing to count"
    );
    feed.set_area([0.0, 0.0, 2.0, 2.0]);
    assert_eq!(feed.area(), Some([0.0, 0.0, 2.0, 2.0]));
    let raw = coroom_session::codec::RawFrame::cpu(
        1,
        (2, 2),
        coroom_session::codec::PixelFormat::I420,
        2,
        vec![16, 16, 16, 16, 128, 128],
    );
    assert!(
        sink.present(DecodedFrame {
            frame: raw,
            cursor: None,
            cursor_shape: None,
        })
        .is_ok()
    );
    assert!(!sink.shown());
    assert!(feed.set_cursor(
        Some(CursorOverlay {
            x: 1,
            y: 1,
            visible: true
        }),
        None
    ));
    assert!(!feed.set_cursor(
        Some(CursorOverlay {
            x: 1,
            y: 1,
            visible: true
        }),
        None
    ));
}

#[test]
fn a_detached_feed_starts_empty_and_counts_its_copies() {
    let feed = VideoFeed::detached();
    assert!(!feed.is_composited());
    assert!(!feed.has_frame());
    assert_eq!(feed.frame_size(), None);
    assert_eq!(feed.cpu_copies(), 0);
    feed.commit_shown();
    assert_eq!(feed.lock().shown, None, "nothing uploaded, nothing shown");
    feed.lock().copies = 2;
    assert_eq!(feed.cpu_copies(), 2);
}
