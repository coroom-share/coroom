use std::time::Duration;

mod capture;
mod channels;
mod config;
mod decode;
mod decode_control;
mod encode;
mod encode_control;
mod frames;
mod pipeline;
mod present;
mod shared;
mod sink;
#[cfg(test)]
mod tests;
mod transfer;

pub(crate) use capture::capture_loop;
pub(crate) use channels::{recv_or_stop, send_latest, spawn_stage};
pub use config::LoopbackConfig;
pub(crate) use decode::decode_loop;
pub(crate) use decode_control::DecodeControl;
pub(crate) use encode::encode_loop;
pub(crate) use encode_control::EncodeControl;
pub use frames::{DecodedFrame, capture_frames_for, capture_gpu_frames, to_raw_frame, video_label};
pub use pipeline::LoopbackPipeline;
pub(crate) use present::present_loop;
pub(crate) use shared::Shared;
pub use sink::{CursorSink, FrameSink, NullSink, PipelineError, SinkError};
pub(crate) use transfer::Compressed;
pub use transfer::extend_frame_id;

pub const CHANNEL_CAPACITY: usize = 2;

const POLL: Duration = Duration::from_millis(50);

const CURSOR_SHAPES: usize = 16;
