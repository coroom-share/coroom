use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use coroom_codec::{PixelFormat, RawFrame};

use super::{PreviewTap, PreviewWorker};

#[test]
fn the_tap_respects_its_period_and_reports_gpu_once() {
    let seen = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&seen);
    let tap = Arc::new(PreviewTap::with(
        Duration::from_secs(3600),
        64,
        Box::new(move |frame| {
            assert!(frame.is_some_and(|f| f.format == PixelFormat::I420));
            counter.fetch_add(1, Ordering::SeqCst);
        }),
    ));
    let frame = RawFrame::cpu(1, (16, 8), PixelFormat::Bgra, 16 * 4, vec![128; 16 * 8 * 4]);
    assert!(tap.wants(&frame), "the first one is due");
    assert!(!tap.wants(&frame), "one per period");
    let mut worker = PreviewWorker::new();
    assert!(
        worker.offer(Arc::clone(&tap), frame).is_none(),
        "it takes the frame"
    );
    let deadline = Instant::now() + Duration::from_secs(20);
    let back = loop {
        let mut back = worker.returned();
        if let Some(back) = back.pop() {
            break back;
        }
        assert!(
            Instant::now() < deadline,
            "the preview thread did not return the frame"
        );
        std::thread::sleep(Duration::from_millis(5));
    };
    assert_eq!(back.frame_id, 1, "it returns it whole");
    assert_eq!(seen.load(Ordering::SeqCst), 1, "one per period");
}
