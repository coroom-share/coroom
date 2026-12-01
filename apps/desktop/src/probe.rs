use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use coroom_render::{
    ColorInfo, ColorMatrix, CursorImage, CursorOverlay, ExternalImageState, ExternalImageUpdate,
    ExternalVulkanImage, NullPresenter, PlanarImage, PlanarLayout, PlaneBuffer, PresentFrame,
    PresentImage, Presenter, Recycle, VulkanDeviceShare, VulkanFrame,
};
use coroom_session::capture::synthetic::SyntheticCapturer;
use coroom_session::capture::{self, Capturer, CursorShape};
use coroom_session::codec::color::{Matrix, Range, Transfer};
use coroom_session::codec::gpu::{
    SharedFeatures, SharedQueueFamily, SharedVulkanDevice, VulkanFrameAccess, VulkanFrameUpdate,
};
use coroom_session::codec::{
    Backend, BufferPool, Codec, ColorSpace, DEFAULT_SLICES, DecodeOutput, DecoderBackend,
    DecoderSet, EncoderConfig, EncoderSet, GpuImage, PixelFormat, RawFrame,
};
use coroom_session::latency::{LatencyLedger, LatencySummary, Stage};
use coroom_session::loopback::{
    DecodedFrame, FrameSink, LoopbackConfig, LoopbackPipeline, SinkError,
};

mod frame;
pub use frame::*;

mod pipeline;
pub use pipeline::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Synthetic,
    Screen,
    Nothing,
}

impl Source {
    pub const fn label(self) -> &'static str {
        match self {
            Source::Synthetic => "synthetic",
            Source::Screen => "screen",
            Source::Nothing => "nothing (voice and chat only)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProbeOptions {
    pub source: Source,
    pub config: LoopbackConfig,
    pub codec: Codec,
    pub encoder: Option<Backend>,
    pub decoder: Option<DecoderBackend>,
}

impl ProbeOptions {
    pub fn h264(source: Source, config: LoopbackConfig) -> Self {
        Self {
            source,
            config,
            codec: Codec::H264,
            encoder: None,
            decoder: None,
        }
    }
}

impl fmt::Display for ProbeOptions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let c = &self.config;
        let backend = |id: Option<&'static str>| id.unwrap_or("auto");
        write!(
            f,
            "{} source, {}×{} at {} fps, {} kbit/s, {} {} (encoder {}, decoder {}), ",
            self.source.label(),
            c.width,
            c.height,
            c.fps,
            c.bitrate_kbps,
            self.codec,
            c.wanted_format(),
            backend(self.encoder.map(Backend::id)),
            backend(self.decoder.map(DecoderBackend::id)),
        )?;
        match c.frames {
            Some(n) => write!(f, "{n} frames"),
            None => f.write_str("no frame limit"),
        }
    }
}

pub struct PresenterSink<P: Presenter> {
    presenter: P,
    cursor: Option<(Arc<CursorShape>, Arc<CursorImage>)>,
}

impl<P: Presenter> PresenterSink<P> {
    pub fn new(presenter: P) -> Self {
        Self {
            presenter,
            cursor: None,
        }
    }

    pub fn presenter(&self) -> &P {
        &self.presenter
    }
}

impl<P: Presenter> FrameSink for PresenterSink<P> {
    fn present(&mut self, decoded: DecodedFrame) -> Result<(), SinkError> {
        if let Some(cursor) = decoded.cursor {
            self.presenter.set_cursor(CursorOverlay {
                x: cursor.x,
                y: cursor.y,
                visible: cursor.visible,
            });
        }
        let image = match (&decoded.cursor_shape, &self.cursor) {
            (Some(shape), Some((last, image))) if Arc::ptr_eq(shape, last) => {
                Some(Arc::clone(image))
            }
            (Some(shape), _) => {
                let image = Arc::new(to_cursor_image(shape));
                self.cursor = Some((Arc::clone(shape), Arc::clone(&image)));
                Some(image)
            }
            (None, _) => None,
        };
        self.presenter.set_cursor_image(image);
        let frame = to_present_frame(decoded.frame)?;
        self.presenter
            .present(&frame)
            .map_err(|err| SinkError(err.to_string()))
    }

    fn cpu_copies(&self) -> u32 {
        self.presenter.cpu_copies()
    }
}

#[cfg(test)]
mod tests;
