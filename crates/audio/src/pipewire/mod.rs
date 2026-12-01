#![cfg(target_os = "linux")]

use std::time::Duration;

mod apps;
mod process;
mod registry;
mod run;
mod sink;
mod sources;
mod stream;

#[cfg(test)]
mod tests;

pub(crate) use apps::AppStreams;
pub use apps::list_devices;
pub use sink::PlaybackSink;
pub use sources::{MicSource, MonitorSource};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(3);

const PLAYBACK_LATENCY: &str = "128/48000";

const CAPTURE_LATENCY: &str = "128/48000";
