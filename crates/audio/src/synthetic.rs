use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

mod device;
mod recording;
mod sink;
mod tone;

#[cfg(test)]
mod tests;

pub use recording::Recording;
pub use tone::ToneSource;

#[derive(Debug)]
pub struct CaptureSink {
    channels: u16,
    latency: Duration,
    paced: bool,
    pull: bool,
    queued_until: Option<Instant>,
    recording: Arc<Mutex<Recording>>,
    started: bool,
    device: Option<(Arc<AtomicBool>, JoinHandle<()>)>,
}
