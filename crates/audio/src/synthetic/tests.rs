use super::recording::lock;
use super::*;
use crate::{AudioConfig, AudioError, AudioSink, AudioSource, FRAME_DURATION};

#[test]
fn the_tone_is_continuous_and_timestamped() {
    let mut source = ToneSource::new(1_000.0, 2).with_amplitude(0.5).unpaced();
    assert_eq!(source.read(&mut Vec::new()), Err(AudioError::Stopped));
    source.start(&AudioConfig::game()).expect("start");
    let mut frame = Vec::new();
    let first = source.read(&mut frame).expect("frame");
    let second = source.read(&mut frame).expect("frame");
    assert_eq!(first.samples, 960);
    assert_eq!(second.captured_at - first.captured_at, FRAME_DURATION);
    assert_eq!(frame[0], frame[1]);
    assert!(frame.iter().map(|s| s.unsigned_abs()).max().unwrap_or(0) > 16_000);
    assert_eq!(source.frames_read(), 2);
}

#[test]
fn a_paced_tone_takes_real_time() {
    let mut source = ToneSource::new(440.0, 1);
    source.start(&AudioConfig::voice()).expect("start");
    let start = Instant::now();
    let mut frame = Vec::new();
    for _ in 0..5 {
        source.read(&mut frame).expect("frame");
    }
    let elapsed = start.elapsed();
    assert!(elapsed >= Duration::from_millis(49), "{elapsed:?}");
}

#[test]
fn the_sink_paces_records_and_estimates_play_times() {
    let mut sink = CaptureSink::new(1);
    assert!(sink.write(&[0; 480]).is_err(), "not started");
    sink.start(&AudioConfig::voice()).expect("start");
    let recording = sink.recording();
    let start = Instant::now();
    let mut played = Vec::new();
    for i in 0..10 {
        let value = if i == 4 { 0 } else { 8_000 };
        played.push(sink.write(&[value; 480]).expect("write").played_at_estimate);
    }
    let elapsed = start.elapsed();
    assert!(elapsed >= Duration::from_millis(65), "{elapsed:?}");
    assert!(
        played.windows(2).all(|w| w[1] - w[0] >= FRAME_DURATION),
        "{played:?}"
    );
    assert!(played[0] >= start + Duration::from_millis(10));
    let recording = lock(&recording).clone();
    coroom_testkit::timing_assert!(
        played.windows(2).all(|w| w[1] - w[0] == FRAME_DURATION),
        "the frames were not contiguous ({} underruns): {played:?}",
        recording.underruns
    );
    assert_eq!(recording.samples.len(), 4_800);
    assert_eq!(recording.longest_silence(-40.0, true), 1);
    assert_eq!(recording.frame_levels().len(), 10);
}

#[test]
fn waiting_for_room_keeps_one_frame_queued() {
    let mut sink = CaptureSink::new(1);
    sink.start(&AudioConfig::voice()).expect("start");
    let mut lead = Vec::new();
    for i in 0..10 {
        let ready_at = sink
            .queued_until
            .map(|until| until - (CaptureSink::BUFFER - FRAME_DURATION));
        sink.wait_ready().expect("room");
        let now = Instant::now();
        let played = sink.write(&[1; 480]).expect("write").played_at_estimate;
        let after = Instant::now();
        lead.push(played - now);
        if i < 2 {
            continue;
        }
        let ready_at = ready_at.expect("there is already a queue");
        assert!(now >= ready_at, "it does not return early: {lead:?}");
        let lateness = now - ready_at;
        let full = FRAME_DURATION + sink.latency;
        assert!(
            played - after <= full + Duration::from_millis(1),
            "more than one frame queued: {:?} since the write; {lead:?}",
            played - after
        );
        assert!(
            lead[i] + lateness + Duration::from_millis(1) >= full,
            "{lead:?}, woke {lateness:?} late"
        );
    }
}
