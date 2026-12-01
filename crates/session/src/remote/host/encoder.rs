use std::sync::atomic::Ordering;

use coroom_codec::{
    Backend, Codec, DEFAULT_SLICES, EncoderConfig, EncoderSet, VideoFormat, encoder_label,
};
use tracing::debug;

use super::ctx::HostCtx;
use crate::loopback::{LoopbackConfig, capture_frames_for};
use crate::remote::{SessionEvent, lock};

pub(super) async fn open_encoder(
    ctx: &HostCtx,
    calibrate: bool,
    codec: Codec,
    format: VideoFormat,
    video: &LoopbackConfig,
    encoders: &EncoderSet,
) -> Result<Backend, String> {
    let config = EncoderConfig {
        codec,
        width: video.width,
        height: video.height,
        fps: video.fps,
        bitrate_kbps: ctx.encode.bitrate_kbps.load(Ordering::Acquire),
        slices: DEFAULT_SLICES,
        format,
    };
    let encoders = encoders.clone();
    let (encoder, calibrated) = tokio::task::spawn_blocking(move || {
        if calibrate {
            encoders.open_calibrated(&config)
        } else {
            encoders.open_remembered(&config)
        }
    })
    .await
    .map_err(|err| err.to_string())?
    .map_err(|err| err.to_string())?;
    let backend = encoder.backend();
    let capture = ctx.core.shared.latest_capture_gpu_frames().or_else(|| {
        lock(&ctx.core.capture_setup)
            .as_ref()
            .map(|setup| setup.0.clone())
    });
    if let Some(capture) = capture
        && let Some(frames) = capture_frames_for(&capture, &encoder.gpu_input())
    {
        debug!(
            %backend,
            ?capture,
            "capture moves to CPU memory: the encoder does not read its images"
        );
        ctx.core.shared.set_capture_gpu_frames(frames);
    }
    let label = encoder_label(codec, backend);
    let label = if format.is_default() {
        label
    } else {
        format!("{label} · {format}")
    };
    let mut detail = format!("encodes {label}");
    if let Some(calibrated) = &calibrated {
        for result in &calibrated.results {
            debug!(codec = %codec, measurement = %result, "encoder calibration");
        }
        detail.push_str(&format!(
            " ({}calibrated: p95 {:.1} ms)",
            if calibrated.from_cache {
                ""
            } else {
                "freshly "
            },
            calibrated.p95.as_secs_f64() * 1000.0
        ));
    }
    if let Some(rate_control) = encoder.rate_control() {
        debug!(codec = %codec, %rate_control, "encoder rate control");
        detail.push_str(&format!("; {rate_control}"));
    }
    ctx.core.ledger.set_video(format!("{codec} · {label}"));
    ctx.encode.replace(encoder);
    super::restart::encoder_opened(ctx);
    ctx.core.emit(SessionEvent::VideoCodec { codec, detail });
    Ok(backend)
}
