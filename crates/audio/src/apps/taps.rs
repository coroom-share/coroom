use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;

use super::{AppFilter, PlayingApp};
use crate::platform::ring::{Arrivals, Shared};
use crate::{AudioError, AudioFormat};

pub(crate) struct Tap {
    pub(crate) shared: Arc<Shared>,
    pub(crate) _guard: Box<dyn Send>,
}

pub(crate) trait AppBackend: Send + Sync + 'static {
    fn playing(&self) -> Result<Vec<PlayingApp>, AudioError>;

    fn open(&self, stream: &str, format: AudioFormat) -> Result<Tap, AudioError>;

    fn label(&self) -> &'static str;

    fn covering(&self, streams: Vec<String>) -> Vec<String> {
        streams
    }
}

pub(super) type Taps = Arc<Mutex<HashMap<String, Tap>>>;

pub(super) struct Scanner {
    pub(super) quit: Arc<AtomicBool>,
    pub(super) thread: Option<JoinHandle<()>>,
}

impl Drop for Scanner {
    fn drop(&mut self) {
        self.quit.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            thread.thread().unpark();
            let _ = thread.join();
        }
    }
}

pub(super) fn sync_taps(
    backend: &dyn AppBackend,
    filter: &AppFilter,
    format: AudioFormat,
    taps: &Taps,
    arrivals: &Arc<Arrivals>,
) {
    let wanted: Vec<String> = match backend.playing() {
        Ok(apps) => apps
            .into_iter()
            .filter(|app| filter.includes(&app.key))
            .flat_map(|app| app.streams)
            .collect(),
        Err(err) => {
            tracing::debug!(%err, "per-application audio: could not list");
            return;
        }
    };
    let wanted = backend.covering(wanted);
    let stale: Vec<String> = {
        let open = taps.lock().unwrap_or_else(PoisonError::into_inner);
        open.keys()
            .filter(|stream| !wanted.contains(stream))
            .cloned()
            .collect()
    };
    for stream in stale {
        let tap = taps
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&stream);
        drop(tap);
    }
    for stream in wanted {
        let open = taps
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .contains_key(&stream);
        if open {
            continue;
        }
        match backend.open(&stream, format) {
            Ok(tap) => {
                tap.shared.notify_arrivals_to(Arc::clone(arrivals));
                taps.lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .insert(stream, tap);
            }
            Err(err) => tracing::debug!(%err, stream, "per-application audio: could not open"),
        }
    }
}

pub(super) fn pace(
    taps: &HashMap<String, Tap>,
    lead: &mut Option<String>,
    format: AudioFormat,
) -> bool {
    let current = lead.as_ref().and_then(|stream| taps.get(stream));
    if current.is_some_and(|tap| tap.shared.has_frame(format)) {
        return true;
    }
    let next = taps
        .iter()
        .find(|(_, tap)| match current {
            Some(_) => tap.shared.backlog_full(format),
            None => tap.shared.has_frame(format),
        })
        .map(|(stream, _)| stream.clone());
    match next {
        Some(stream) => {
            *lead = Some(stream);
            true
        }
        None => false,
    }
}
