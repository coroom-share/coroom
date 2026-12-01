use std::time::{Duration, Instant};

use super::encode_harness::{EncodeHarness, cpu_frame, wait_until};

#[test]
fn a_failing_encoder_is_reported_and_the_thread_waits_for_a_new_one() {
    let harness = EncodeHarness::start_broken();
    let mut next = 0;
    let mut failure = None;
    let deadline = Instant::now() + Duration::from_secs(20);
    while failure.is_none() {
        assert!(Instant::now() < deadline, "the failure is never reported");
        harness.frames.send(cpu_frame(next)).unwrap();
        next += 1;
        std::thread::sleep(Duration::from_millis(10));
        failure = harness.control.take_failure();
    }
    assert!(
        failure.is_some_and(|why| why.contains("device was lost")),
        "the reason goes to whoever restarts it"
    );
    assert_eq!(harness.control.take_failure(), None, "reported once");
    harness.replace_working();
    let mut sent_at = Instant::now();
    wait_until("a frame from the new encoder", || {
        if !harness.encoded.lock().unwrap().is_empty() {
            return true;
        }
        if sent_at.elapsed() >= Duration::from_millis(50) {
            harness.frames.send(cpu_frame(next)).unwrap();
            next += 1;
            sent_at = Instant::now();
        }
        false
    });
    let (_, encoded) = harness.stop();
    assert!(!encoded.is_empty());
}
