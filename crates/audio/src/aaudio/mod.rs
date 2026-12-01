#![cfg(target_os = "android")]

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::platform::ring::Pull;
use crate::{AudioFormat, DeviceCounters, PlatformProcessing};

mod mic;
mod open;
mod playing;
mod recording;
mod render;
mod sink;
mod stream;

pub use mic::MicSource;

use playing::Playing;

const STOP_TIMEOUT: Duration = Duration::from_millis(200);

const REOPEN_BACKOFF: Duration = Duration::from_secs(1);

const VOICE_COMMUNICATION: PlatformProcessing = PlatformProcessing {
    echo_cancellation: true,
    noise_suppression: true,
    gain_control: true,
};

pub struct PlaybackSink {
    device: Option<String>,
    format: AudioFormat,
    pull: Option<Arc<Mutex<Pull>>>,
    playing: Option<Playing>,
    past: DeviceCounters,
    last_reopen: Option<Instant>,
}
