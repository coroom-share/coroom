mod fake;
mod flows;
mod recovery;
mod units;

use super::{Factory, MediaCodecDecoder};
use crate::gpu::GpuImage;
use crate::mediacodec::info::{AndroidDecoderInfo, MIME_HEVC};
use crate::mediacodec::surface::{SurfaceFrame, SurfaceSlot};
use crate::{Codec, EncodedSlice, RawFrame, StreamHint};
use fake::Fake;

fn info(name: &str, mime: &str) -> AndroidDecoderInfo {
    AndroidDecoderInfo {
        name: name.to_owned(),
        mime: mime.to_owned(),
        hardware: true,
        secure_required: false,
        low_latency: false,
        adaptive_playback: false,
        max_width: 3840,
        max_height: 2160,
        max_fps: 60,
        achievable_fps: None,
        main10: false,
        yuv444: false,
    }
}

fn open(fake: &Fake, slot: &SurfaceSlot, hint: Option<StreamHint>) -> MediaCodecDecoder<Fake> {
    let shared = fake.clone();
    let factory: Factory<Fake> = Box::new(move |_params, surface| {
        shared.lock().surfaces.push(surface.cloned());
        Ok(shared.clone())
    });
    MediaCodecDecoder::open(
        Codec::Hevc,
        info("c2.example.hevc.decoder", MIME_HEVC),
        hint,
        slot,
        factory,
    )
    .expect("opens")
}

fn slice(frame_id: u64, keyframe: bool, len: usize) -> EncodedSlice {
    EncodedSlice {
        frame_id,
        index: 0,
        count: 1,
        keyframe,
        data: vec![0; len],
    }
}

fn surface_frame(frame: &RawFrame) -> &SurfaceFrame {
    match frame.gpu.as_ref() {
        Some(GpuImage::MediaCodec(image)) => image,
        other => panic!("expected a MediaCodec frame: {other:?}"),
    }
}
