use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use coroom_capture::{CaptureError, CaptureOptions, CaptureTarget, CapturedFrame, Capturer};
use crossbeam_channel::bounded;

use crate::latency::{LatencyLedger, Stage};
use crate::loopback::channels::recv_latest;
use crate::loopback::encode_control::BitrateGate;
use crate::loopback::{CHANNEL_CAPACITY, LoopbackConfig, Shared, capture_loop, send_latest};

struct Closed;

impl Capturer for Closed {
    fn targets(&self) -> Result<Vec<CaptureTarget>, CaptureError> {
        Ok(Vec::new())
    }

    fn start(&mut self, _target: &CaptureTarget) -> Result<(), CaptureError> {
        Ok(())
    }

    fn next_frame(&mut self) -> Result<CapturedFrame, CaptureError> {
        Err(CaptureError::TargetLost)
    }

    fn stop(&mut self) {}
}

#[test]
fn a_lost_source_keeps_the_room_without_sharing() {
    let shared = Arc::new(Shared::default());
    let ledger = Arc::new(LatencyLedger::new());
    let (tx, rx) = bounded::<CapturedFrame>(CHANNEL_CAPACITY);
    let capture = {
        let (shared, ledger, evict) = (Arc::clone(&shared), Arc::clone(&ledger), rx.clone());
        thread::spawn(move || capture_loop(Box::new(Closed), tx, evict, &shared, &ledger))
    };
    assert!(shared.sharing());
    let started = Instant::now();
    while shared.sharing() {
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "the capture did not stop sharing"
        );
        thread::sleep(Duration::from_millis(5));
    }
    assert!(shared.take_source_lost(), "reports it");
    assert!(!shared.take_source_lost(), "only once");
    assert!(!shared.stopping(), "the session goes on");
    shared.finish(None);
    assert_eq!(capture.join().expect("thread"), Ok(()));
    assert!(rx.try_recv().is_err(), "no frames");
}

#[test]
fn live_capture_options_are_taken_once_and_kept_for_the_next_capturer() {
    let shared = Shared::default();
    assert_eq!(shared.take_capture_options(), None);
    assert_eq!(shared.latest_capture_options(), None);
    let first = CaptureOptions {
        max_fps: 30,
        hdr: false,
        max_size: Some((640, 360)),
    };
    let second = CaptureOptions {
        max_fps: 15,
        ..first
    };
    shared.set_capture_options(first);
    shared.set_capture_options(second);
    assert_eq!(shared.take_capture_options(), Some(second));
    assert_eq!(shared.take_capture_options(), None, "already applied");
    assert_eq!(shared.latest_capture_options(), Some(second));
}

#[test]
fn the_stream_size_is_the_capture_fitted_into_the_maximum() {
    let video = LoopbackConfig {
        width: 1920,
        height: 1080,
        ..LoopbackConfig::default()
    };
    assert_eq!(video.stream_size((3840, 2160)), (1920, 1080));
    assert_eq!(video.stream_size((2560, 1080)), (1920, 810));
    assert_eq!(
        video.stream_size((1366, 768)),
        (1366, 768),
        "what fits is left alone"
    );
    assert_eq!(
        video.stream_size((3840, 2160)),
        coroom_capture::synthetic::fit((3840, 2160), (1920, 1080))
    );
    let shared = Shared::default();
    assert_eq!(shared.captured_size(), None);
    assert!(shared.note_captured_size((3840, 2160)));
    assert!(
        !shared.note_captured_size((3840, 2160)),
        "no change, no notice"
    );
    assert!(shared.note_captured_size((1280, 720)));
    assert_eq!(shared.captured_size(), Some((1280, 720)));
}

#[test]
fn latest_wins_drops_the_oldest() {
    let ledger = LatencyLedger::new();
    let (tx, rx) = bounded::<u32>(CHANNEL_CAPACITY);
    for i in 0..5 {
        send_latest(&tx, &rx, i, &ledger, Stage::Encoded).unwrap();
    }
    assert_eq!(rx.try_recv(), Ok(3));
    assert_eq!(rx.try_recv(), Ok(4));
    assert_eq!(ledger.summary().drops[Stage::Encoded.index()].count, 3);
}

#[test]
fn the_consumer_takes_the_newest_frame() {
    let ledger = LatencyLedger::new();
    let shared = Shared::default();
    let (tx, rx) = bounded::<u32>(CHANNEL_CAPACITY);
    tx.send(1).unwrap();
    tx.send(2).unwrap();
    assert_eq!(recv_latest(&rx, &shared, &ledger, Stage::Encoded), Some(2));
    assert_eq!(ledger.summary().drops[Stage::Encoded.index()].count, 1);
    drop(tx);
    assert_eq!(recv_latest(&rx, &shared, &ledger, Stage::Encoded), None);
}

#[test]
fn the_bitrate_gate_spaces_reopens_but_not_live_changes() {
    let start = Instant::now();
    let mut gate = BitrateGate::default();
    assert_eq!(gate.decide(10_000, false, start), Some(10_000));
    assert_eq!(gate.decide(9_000, false, start), None);
    assert_eq!(gate.decide(8_000, false, start), Some(8_000));
    let at = |ms| start + Duration::from_millis(ms);
    assert_eq!(gate.decide(10_000, false, at(1_000)), None);
    assert_eq!(gate.decide(10_000, false, at(4_000)), Some(10_000));
    assert_eq!(gate.decide(13_000, false, at(5_000)), None);
    let mut live = BitrateGate::default();
    assert_eq!(live.decide(10_000, true, start), Some(10_000));
    assert_eq!(live.decide(10_100, true, start), Some(10_100));
}
