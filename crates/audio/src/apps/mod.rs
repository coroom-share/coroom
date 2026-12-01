use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use crate::AudioFormat;
use crate::mix::Mixer;
use crate::platform::ring::Arrivals;

mod filter;
mod mix;
mod source;
mod taps;

#[cfg(test)]
mod tests;

pub use filter::AppFilter;
pub(crate) use taps::AppBackend;
#[cfg(any(
    all(feature = "pipewire", target_os = "linux"),
    all(feature = "wasapi", windows),
    test
))]
pub(crate) use taps::Tap;
use taps::{Scanner, Taps};

pub const RESCAN: Duration = Duration::from_secs(1);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayingApp {
    pub key: String,
    pub name: String,
    pub(crate) streams: Vec<String>,
}

impl PlayingApp {
    pub fn new(key: &str, name: &str, streams: Vec<String>) -> Self {
        Self {
            key: normalize(key),
            name: if name.trim().is_empty() {
                key.to_owned()
            } else {
                name.trim().to_owned()
            },
            streams,
        }
    }
}

pub fn normalize(key: &str) -> String {
    key.trim().to_lowercase()
}

pub struct AppMixSource {
    backend: Arc<dyn AppBackend>,
    filter: Arc<Mutex<AppFilter>>,
    format: AudioFormat,
    taps: Taps,
    scanner: Option<Scanner>,
    mixer: Mixer,
    arrivals: Arc<Arrivals>,
    lead: Option<String>,
    last_audio: Option<Instant>,
    next_tick: Option<Instant>,
    scratch: Vec<i16>,
}

impl AppMixSource {
    pub(crate) fn new(backend: Arc<dyn AppBackend>, filter: AppFilter) -> Self {
        Self {
            backend,
            filter: Arc::new(Mutex::new(filter)),
            format: AudioFormat::GAME,
            taps: Arc::default(),
            scanner: None,
            mixer: Mixer::new(AudioFormat::GAME.channels),
            arrivals: Arc::default(),
            lead: None,
            last_audio: None,
            next_tick: None,
            scratch: Vec::new(),
        }
    }
}

impl AppMixSource {
    fn filter(&self) -> AppFilter {
        self.filter
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}
