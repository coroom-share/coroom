use std::time::Duration;

pub mod apps;
pub mod codec;
pub mod follow;
pub mod jitter;
pub mod mix;
pub mod pacing;
pub mod processing;
pub mod realtime;
pub mod sync;
pub mod synthetic;

#[cfg(feature = "aaudio")]
pub mod aaudio;
#[cfg(feature = "pipewire")]
pub mod pipewire;
#[cfg(feature = "wasapi")]
pub mod wasapi;

mod device;
mod error;
mod format;
mod pcm;
mod platform;
mod sink;
mod source;

pub use device::{DeviceCounters, DeviceInfo, DeviceKind, GameCapture, PlatformProcessing, Render};
pub use error::AudioError;
pub use format::{AudioConfig, AudioFormat, Captured, Played};
pub use pcm::{f32_to_i16, i16_to_f32, rms_dbfs};
pub use platform::{game_source, list_devices, mic_source, playback_sink, playing_apps, status};
pub use sink::AudioSink;
pub use source::AudioSource;

pub const SAMPLE_RATE_HZ: u32 = 48_000;

pub const FRAME_DURATION_MS: u32 = 10;

pub const FRAME_DURATION: Duration = Duration::from_millis(FRAME_DURATION_MS as u64);

pub const SAMPLES_PER_CHANNEL: usize = (SAMPLE_RATE_HZ / 1000 * FRAME_DURATION_MS) as usize;

pub const MAX_FRAME_SAMPLES: usize = SAMPLES_PER_CHANNEL * 2;

pub const DEVICE_LATENCY: Duration = FRAME_DURATION;
