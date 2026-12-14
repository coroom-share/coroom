#![cfg(target_os = "windows")]

use std::time::Duration;

mod clock;
mod devices;
mod endpoint;
mod open;
mod running;
mod sessions;
mod shared;
mod sink;
mod sources;
mod stream;
mod thread;
mod watch;

#[cfg(test)]
mod tests;

pub use devices::{app_key_for_pid, list_devices, process_loopback_status};
pub(crate) use sessions::AppSessions;
pub use sink::PlaybackSink;
pub use sources::{LoopbackSource, MicSource, ProcessLoopbackSource};

const OPEN_TIMEOUT: Duration = Duration::from_secs(5);

const CAPTURE_BUFFER_HNS: i64 = 500_000;

const RENDER_BUFFER_HNS: i64 = 500_000;
