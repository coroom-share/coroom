use std::sync::atomic::Ordering;
use std::thread;
use std::time::{Duration, Instant};

use coroom_capture::GpuFrames;
use coroom_testkit::timing_assert;

use super::encode_harness::{EncodeHarness, cpu_frame, wait_until};
use crate::loopback::encode_control::REOPEN_INCREASE_PERIOD;

#[test]
fn a_fluctuating_target_reopens_a_non_live_encoder_a_bounded_number_of_times() {
    const PER_TARGET: usize = 3;
    for live in [false, true] {
        let harness = EncodeHarness::start(live, 10_000);
        let targets = [
            10_000, 11_000, 12_100, 11_000, 7_000, 15_000, 10_000, 16_000,
        ];
        let mut changes = 0;
        let started = Instant::now();
        for (i, frame) in (0..(targets.len() * PER_TARGET) as u64).enumerate() {
            let target = targets[(i / PER_TARGET) % targets.len()];
            let previous = harness.control.bitrate_kbps.swap(target, Ordering::SeqCst);
            if previous != target {
                changes += 1;
            }
            harness.frames.send(cpu_frame(frame)).unwrap();
            harness.wait_encoded(frame, 1);
        }
        let elapsed = started.elapsed();
        let (bitrates, encoded) = harness.stop();
        let bitrates = bitrates as usize;
        let keyframes = encoded.iter().filter(|(_, keyframe)| *keyframe).count();
        if live {
            assert_eq!(
                bitrates,
                changes + 1,
                "{bitrates} bitrate changes out of {changes}: {encoded:?}"
            );
        } else {
            assert!(
                bitrates >= 2 && bitrates < changes + 1,
                "{bitrates} reopens out of {changes} changes"
            );
            assert!(keyframes >= 2, "{encoded:?}");
            if elapsed < REOPEN_INCREASE_PERIOD {
                assert_eq!(bitrates, 2, "{bitrates} reopens out of {changes} changes");
                assert_eq!(keyframes, 2, "{keyframes} keyframes: {encoded:?}");
            } else {
                timing_assert!(
                    bitrates == 2,
                    "{bitrates} reopens out of {changes} changes in {elapsed:?}"
                );
                timing_assert!(
                    keyframes == 2,
                    "{keyframes} keyframes in {elapsed:?}: {encoded:?}"
                );
            }
        }
    }
}

#[test]
fn an_encoder_that_cannot_import_gpu_images_switches_the_capture_to_cpu() {
    let harness = EncodeHarness::start_with(true, 10_000, 2);
    assert_eq!(harness.shared.take_capture_gpu_frames(), None);
    for frame in 0..4 {
        harness.frames.send(cpu_frame(frame)).unwrap();
        thread::sleep(Duration::from_millis(10));
    }
    let mut next = 4;
    let mut sent_at = Instant::now();
    wait_until("an encoded frame", || {
        if !harness.encoded.lock().unwrap().is_empty() {
            return true;
        }
        if sent_at.elapsed() >= Duration::from_millis(100) {
            harness.frames.send(cpu_frame(next)).unwrap();
            next += 1;
            sent_at = Instant::now();
        }
        false
    });
    assert_eq!(
        harness.shared.take_capture_gpu_frames(),
        Some(GpuFrames::Off),
        "asks the running capture for CPU memory"
    );
    assert_eq!(harness.shared.take_capture_gpu_frames(), None, "once");
    assert_eq!(
        harness.shared.latest_capture_gpu_frames(),
        Some(GpuFrames::Off),
        "and the one adopted later starts that way"
    );
    let (_, encoded) = harness.stop();
    let ids: Vec<u64> = encoded.iter().map(|(id, _)| *id).collect();
    assert!(
        !ids.is_empty() && ids.iter().all(|&id| id >= 2),
        "the first two are lost; the thread goes on: {ids:?}"
    );
    timing_assert!(ids == [2, 3], "encoded {ids:?}: the thread batched frames");
}
