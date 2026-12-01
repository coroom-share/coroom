use std::time::{Duration, Instant};

use coroom_capture::Capturer;
use coroom_capture::idle::IdleCapturer;

#[test]
fn an_idle_source_waits_and_gives_nothing() {
    let mut idle = IdleCapturer::new();
    assert!(idle.shares_nothing());
    let target = idle.targets().expect("target").remove(0);
    idle.start(&target).expect("starts");
    let start = Instant::now();
    let frame = idle
        .next_frame_timeout(Duration::from_millis(20))
        .expect("no error");
    assert!(frame.is_none());
    assert!(
        start.elapsed() >= Duration::from_millis(20),
        "waits, does not spin"
    );
    assert!(idle.next_frame().is_err());
}
