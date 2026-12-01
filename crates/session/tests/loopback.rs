use std::sync::Arc;
use std::time::Duration;

use coroom_session::capture::synthetic::SyntheticCapturer;
use coroom_session::capture::{CaptureOptions, GpuFrames};
use coroom_session::codec::GpuInput;
use coroom_session::codec::openh264::{OpenH264Decoder, OpenH264Encoder};
use coroom_session::latency::{LatencyLedger, Stage};
use coroom_session::loopback::{
    LoopbackConfig, LoopbackPipeline, NullSink, PipelineError, capture_frames_for,
    capture_gpu_frames, extend_frame_id,
};

#[test]
fn capture_options_carry_the_maximum_size() {
    let video = LoopbackConfig {
        width: 1280,
        height: 720,
        fps: 90,
        ..LoopbackConfig::default()
    };
    assert_eq!(
        video.capture_options(),
        CaptureOptions {
            max_fps: 90,
            hdr: false,
            max_size: Some((1280, 720)),
        }
    );
}

#[test]
fn frame_ids_survive_the_32_bit_wrap() {
    assert_eq!(extend_frame_id(None, 7), 7);
    assert_eq!(extend_frame_id(Some(7), 8), 8);
    assert_eq!(extend_frame_id(Some(u64::from(u32::MAX)), 0), 1 << 32);
    assert_eq!(
        extend_frame_id(Some((1 << 32) + 1), u32::MAX),
        u64::from(u32::MAX)
    );
    assert_eq!(extend_frame_id(Some((5 << 32) + 10), 12), (5 << 32) + 12);
}

#[test]
fn a_small_pipeline_presents_every_stage() {
    let ledger = Arc::new(LatencyLedger::new());
    let config = LoopbackConfig {
        width: 320,
        height: 180,
        fps: 60,
        bitrate_kbps: 1_000,
        frames: Some(30),
        yuv444: false,
        hdr: false,
    };
    let pipeline = LoopbackPipeline::start(
        Box::new(SyntheticCapturer::new(320, 180, 60)),
        Box::new(OpenH264Encoder::new()),
        Box::new(OpenH264Decoder::new().unwrap()),
        Box::new(NullSink),
        Arc::clone(&ledger),
        config,
    )
    .unwrap();
    assert!(pipeline.wait(Duration::from_secs(20)), "finished in time");
    assert_eq!(pipeline.failure(), None);
    let summary = pipeline.stop();
    assert!(summary.frames_presented >= 30, "{summary}");
    let complete = ledger
        .timelines()
        .iter()
        .filter(|timeline| timeline.is_complete())
        .count();
    assert!(complete >= 30, "{summary}");
    for span in &summary.spans {
        assert!(span.samples >= 30, "{summary}");
    }
    let per_stage: Vec<(Stage, f64)> = summary
        .cpu_copies
        .iter()
        .map(|copies| (copies.stage, copies.per_frame))
        .collect();
    assert_eq!(
        per_stage,
        vec![
            (Stage::Captured, 0.0),
            (Stage::Encoded, 1.0),
            (Stage::Decoded, 1.0),
            (Stage::Presented, 0.0)
        ],
        "{summary}"
    );
}

#[test]
fn gpu_inputs_become_capture_requests() {
    assert_eq!(capture_gpu_frames(&GpuInput::None), GpuFrames::Off);
    assert_eq!(capture_gpu_frames(&GpuInput::D3D11), GpuFrames::D3D11);
    assert_eq!(
        capture_gpu_frames(&GpuInput::DmaBuf {
            modifiers: vec![0, 7]
        }),
        GpuFrames::DmaBuf {
            modifiers: vec![0, 7]
        }
    );
}

#[test]
fn the_capture_leaves_gpu_images_only_for_an_encoder_that_reads_none() {
    let dmabuf = GpuFrames::DmaBuf { modifiers: vec![0] };
    assert_eq!(
        capture_frames_for(&dmabuf, &GpuInput::None),
        Some(GpuFrames::Off),
        "NVENC or software with DMA-BUF"
    );
    assert_eq!(
        capture_frames_for(&GpuFrames::D3D11, &GpuInput::None),
        Some(GpuFrames::Off),
        "software with D3D11"
    );
    assert_eq!(
        capture_frames_for(&dmabuf, &GpuInput::DmaBuf { modifiers: vec![1] }),
        None,
        "with GPU on both sides the encoder decides on import"
    );
    assert_eq!(capture_frames_for(&GpuFrames::Off, &GpuInput::None), None);
    assert_eq!(
        capture_frames_for(&GpuFrames::Off, &GpuInput::D3D11),
        None,
        "on the CPU there is nothing to download"
    );
}

#[test]
fn start_reports_configuration_errors() {
    let err = LoopbackPipeline::start(
        Box::new(SyntheticCapturer::new(321, 180, 60)),
        Box::new(OpenH264Encoder::new()),
        Box::new(OpenH264Decoder::new().unwrap()),
        Box::new(NullSink),
        Arc::new(LatencyLedger::new()),
        LoopbackConfig {
            width: 321,
            ..LoopbackConfig::default()
        },
    )
    .unwrap_err();
    assert!(matches!(err, PipelineError::Codec(_)), "{err}");
}
