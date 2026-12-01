use std::sync::Arc;
use std::time::{Duration, Instant};

use coroom_desktop::probe::{
    PresenterSink, ProbeOptions, Source, incomplete_presented, start_pipeline,
};
use coroom_render::NullPresenter;
use coroom_session::latency::{LatencyLedger, Stage};
use coroom_session::loopback::LoopbackConfig;
use coroom_testkit::timing_assert;

const FRAMES: u64 = 120;

#[test]
fn synthetic_720p60_pipeline_meets_the_regression_bounds() {
    let options = ProbeOptions::h264(
        Source::Synthetic,
        LoopbackConfig {
            width: 1280,
            height: 720,
            fps: 60,
            bitrate_kbps: 10_000,
            frames: Some(FRAMES),
            yuv444: false,
            hdr: false,
        },
    );
    let ledger = Arc::new(LatencyLedger::new());
    let sink = Box::new(PresenterSink::new(NullPresenter::new()));
    let pipeline = start_pipeline(&options, sink, Arc::clone(&ledger)).expect("start");
    let deadline = Instant::now() + Duration::from_secs(120);
    while !pipeline.wait(Duration::from_millis(250)) {
        assert!(
            Instant::now() < deadline,
            "the test did not finish in 2 minutes"
        );
    }
    assert_eq!(pipeline.failure(), None);
    let summary = pipeline.stop();
    println!("{summary}");

    assert!(summary.frames_presented >= FRAMES, "{summary}");

    let presented = summary.frames_presented as f64;
    let drops_at = |stage: Stage| summary.drops[stage.index()].count as f64;
    let lost_after_encoding: f64 = [
        Stage::Sent,
        Stage::Received,
        Stage::Decoded,
        Stage::Presented,
    ]
    .into_iter()
    .map(drops_at)
    .sum();
    let delivered = presented / (presented + lost_after_encoding);
    assert!(
        delivered > 0.5,
        "{:.1} % of the encoded frames were presented\n{summary}",
        delivered * 100.0
    );
    timing_assert!(
        delivered >= 0.95,
        "{:.1} % of the encoded frames were presented\n{summary}",
        delivered * 100.0
    );
    let overall = presented / (presented + summary.drops_total as f64);
    println!(
        "Presented: {:.1} % of the encoded, {:.1} % of the total",
        delivered * 100.0,
        overall * 100.0
    );
    timing_assert!(
        overall >= 0.70,
        "{:.1} % of the frames were presented\n{summary}",
        overall * 100.0
    );

    let presented = ledger
        .timelines()
        .iter()
        .filter(|timeline| timeline.at(Stage::Presented).is_some())
        .count();
    assert!(presented as u64 >= FRAMES, "{summary}");
    assert_eq!(
        incomplete_presented(&ledger),
        0,
        "every presented frame has the eight stages"
    );
    for span in &summary.spans {
        assert!(span.samples as u64 >= FRAMES, "{span:?}");
    }

    let p95_ms = summary.total.p95_us as f64 / 1000.0;
    timing_assert!(p95_ms < 150.0, "total p95 of {p95_ms:.1} ms\n{summary}");
}

#[test]
fn synthetic_av1_pipeline_presents_with_the_cursor_shape() {
    use coroom_session::codec::{Backend, Codec, DecoderBackend};
    use coroom_session::loopback::{DecodedFrame, FrameSink, SinkError};
    use std::sync::Mutex;

    struct ShapeSink(Arc<Mutex<Vec<Option<u64>>>>);

    impl FrameSink for ShapeSink {
        fn present(&mut self, frame: DecodedFrame) -> Result<(), SinkError> {
            let mut seen = self.0.lock().unwrap_or_else(|p| p.into_inner());
            seen.push(frame.cursor_shape.map(|shape| shape.shape_id));
            Ok(())
        }
    }

    let mut options = ProbeOptions::h264(
        Source::Synthetic,
        LoopbackConfig {
            width: 640,
            height: 360,
            fps: 60,
            bitrate_kbps: 4_000,
            frames: Some(90),
            yuv444: false,
            hdr: false,
        },
    );
    options.codec = Codec::Av1;
    options.encoder = Some(Backend::Software);
    options.decoder = Some(DecoderBackend::Software);
    let ledger = Arc::new(LatencyLedger::new());
    let seen = Arc::new(Mutex::new(Vec::new()));
    let pipeline = start_pipeline(
        &options,
        Box::new(ShapeSink(Arc::clone(&seen))),
        Arc::clone(&ledger),
    )
    .expect("start with AV1");
    let deadline = Instant::now() + Duration::from_secs(120);
    while !pipeline.wait(Duration::from_millis(250)) {
        assert!(
            Instant::now() < deadline,
            "the AV1 test did not finish:\n{}",
            ledger.summary()
        );
    }
    assert_eq!(pipeline.failure(), None);
    let summary = pipeline.stop();
    println!("{summary}");
    assert!(summary.frames_presented >= 90, "{summary}");
    assert_eq!(
        summary.video.as_deref(),
        Some("AV1 · SVT-AV1 → dav1d"),
        "{summary}"
    );
    let seen = seen.lock().unwrap_or_else(|p| p.into_inner());
    let shape = coroom_session::capture::synthetic::CURSOR_SHAPE_ID;
    assert!(seen.iter().all(|id| *id == Some(shape)), "{seen:?}");
}
