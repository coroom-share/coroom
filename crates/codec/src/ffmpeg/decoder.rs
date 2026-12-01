mod buffer;
mod decode;
mod download;
mod gpu;
mod map;

use std::sync::Arc;
use std::time::Instant;

use rsmpeg::avcodec::{AVCodec, AVCodecContext, AVCodecRef};
use rsmpeg::avutil::{AVFrame, AVHWDeviceContext, AVHWFramesContext};
use rsmpeg::ffi;

use super::vulkan::{SemaphoreWaiter, device_from_shared};
use super::{create_device, decoder_device, decoder_name, hw_pixel_format};
use crate::pool::BufferPool;
use crate::{Codec, CodecError, DecodeOutput, DecoderBackend};

const EXTRA_HW_FRAMES: i32 = 6;

const GPU_WAIT_NS: u64 = 100_000_000;

struct PendingGpu {
    device: usize,
    semaphore: u64,
    value: u64,
    since: Instant,
}

fn low_latency_options(codec: Codec, backend: DecoderBackend) -> Vec<(&'static str, String)> {
    let threading = if codec == Codec::Av1 && backend == DecoderBackend::Software {
        ("max_frame_delay", "1")
    } else {
        ("thread_type", "slice")
    };
    [("flags", "low_delay"), threading]
        .into_iter()
        .map(|(key, value)| (key, value.to_owned()))
        .collect()
}

pub struct FfmpegDecoder {
    codec: Codec,
    backend: DecoderBackend,
    av_codec: AVCodecRef<'static>,
    device: Option<AVHWDeviceContext>,
    hw_format: ffi::AVPixelFormat,
    ctx: AVCodecContext,
    hw_frames: u64,
    sw_frames: u64,
    output: DecodeOutput,
    device_is_shared: bool,
    map_device: Option<AVHWDeviceContext>,
    map_frames: Option<(usize, AVHWFramesContext)>,
    map_failed: bool,
    copies: u32,
    gpu_frames: u64,
    waiters: Vec<(usize, SemaphoreWaiter)>,
    pending_gpu: Option<PendingGpu>,
    pool: Arc<BufferPool>,
}

struct FrameKeep(#[allow(dead_code)] AVFrame);

unsafe impl Send for FrameKeep {}
unsafe impl Sync for FrameKeep {}

impl std::fmt::Debug for FfmpegDecoder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FfmpegDecoder")
            .field("codec", &self.codec)
            .field("backend", &self.backend)
            .field("hw_frames", &self.hw_frames)
            .field("sw_frames", &self.sw_frames)
            .finish_non_exhaustive()
    }
}

impl FfmpegDecoder {
    pub fn new(codec: Codec, backend: DecoderBackend) -> Result<Self, CodecError> {
        Self::with_output(codec, backend, DecodeOutput::Cpu)
    }

    pub fn with_output(
        codec: Codec,
        backend: DecoderBackend,
        output: DecodeOutput,
    ) -> Result<Self, CodecError> {
        if backend == DecoderBackend::MediaCodec {
            return Err(CodecError::DecoderUnavailable(backend));
        }
        super::init_logging();
        let av_codec = AVCodec::find_decoder_by_name(decoder_name(codec, backend))
            .ok_or(CodecError::DecoderUnavailable(backend))?;
        let device_type = decoder_device(backend);
        if let Some(device) = device_type {
            let supported = (0..)
                .map_while(|index| av_codec.hw_config(index))
                .any(|config| {
                    config.device_type == device
                        && config.methods & super::HW_CONFIG_DEVICE_CTX != 0
                });
            if !supported {
                return Err(CodecError::DecoderUnavailable(backend));
            }
        }
        let shared = match &output {
            DecodeOutput::Gpu {
                vulkan: Some(shared),
            } if backend == DecoderBackend::Vulkan => device_from_shared(shared).ok(),
            _ => None,
        };
        let device_is_shared = shared.is_some();
        let device = match (shared, device_type) {
            (Some(shared), _) => Some(shared),
            (None, Some(device)) => {
                Some(create_device(device).map_err(|_| CodecError::DecoderUnavailable(backend))?)
            }
            (None, None) => None,
        };
        let ctx = Self::open(&av_codec, codec, backend, device.as_ref(), output.is_gpu())?;
        Ok(Self {
            codec,
            backend,
            av_codec,
            device,
            hw_format: device_type.map_or(ffi::AV_PIX_FMT_NONE, hw_pixel_format),
            ctx,
            hw_frames: 0,
            sw_frames: 0,
            output,
            device_is_shared,
            map_device: None,
            map_frames: None,
            map_failed: false,
            copies: 0,
            gpu_frames: 0,
            waiters: Vec::new(),
            pending_gpu: None,
            pool: BufferPool::shared(),
        })
    }

    fn open(
        av_codec: &AVCodec,
        codec: Codec,
        backend: DecoderBackend,
        device: Option<&AVHWDeviceContext>,
        gpu_output: bool,
    ) -> Result<AVCodecContext, CodecError> {
        let mut ctx = AVCodecContext::new(av_codec);
        if let Some(device) = device {
            ctx.set_hw_device_ctx(device.clone());
            if gpu_output {
                unsafe { (*ctx.as_mut_ptr()).extra_hw_frames = EXTRA_HW_FRAMES };
            }
        }
        super::open_codec(&mut ctx, &low_latency_options(codec, backend)).map_err(|err| {
            CodecError::Unsupported(format!(
                "could not open {}: {}",
                av_codec.name().to_string_lossy(),
                super::describe(&err)
            ))
        })?;
        Ok(ctx)
    }

    pub fn output_counts(&self) -> (u64, u64) {
        (self.hw_frames, self.sw_frames)
    }

    pub fn gpu_frames(&self) -> u64 {
        self.gpu_frames
    }

    pub fn shares_presenter_device(&self) -> bool {
        self.device_is_shared
    }

    fn on_gpu(&self, frame: &AVFrame) -> bool {
        self.hw_format != ffi::AV_PIX_FMT_NONE && frame.format == self.hw_format
    }
}
