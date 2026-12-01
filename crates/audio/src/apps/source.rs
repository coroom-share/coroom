use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, PoisonError};
use std::thread;

use super::taps::{Scanner, Tap, sync_taps};
use super::{AppFilter, AppMixSource, RESCAN};
use crate::mix::Mixer;
use crate::{AudioConfig, AudioError, AudioFormat, AudioSource, Captured};

impl AudioSource for AppMixSource {
    fn format(&self) -> AudioFormat {
        self.format
    }

    fn start(&mut self, config: &AudioConfig) -> Result<(), AudioError> {
        self.stop();
        self.format = config.format;
        self.mixer = Mixer::new(config.format.channels);
        self.backend.playing()?;
        let filter = self.filter();
        sync_taps(
            self.backend.as_ref(),
            &filter,
            self.format,
            &self.taps,
            &self.arrivals,
        );
        let quit = Arc::new(AtomicBool::new(false));
        let thread = {
            let quit = Arc::clone(&quit);
            let backend = Arc::clone(&self.backend);
            let filter = Arc::clone(&self.filter);
            let format = self.format;
            let taps = Arc::clone(&self.taps);
            let arrivals = Arc::clone(&self.arrivals);
            thread::Builder::new()
                .name("audio-apps".into())
                .spawn(move || {
                    while !quit.load(Ordering::Relaxed) {
                        thread::park_timeout(RESCAN);
                        if quit.load(Ordering::Relaxed) {
                            break;
                        }
                        let filter = filter
                            .lock()
                            .unwrap_or_else(PoisonError::into_inner)
                            .clone();
                        sync_taps(backend.as_ref(), &filter, format, &taps, &arrivals);
                    }
                })
                .map_err(|err| AudioError::Backend(format!("could not create the thread: {err}")))?
        };
        self.scanner = Some(Scanner {
            quit,
            thread: Some(thread),
        });
        self.lead = None;
        self.last_audio = None;
        self.next_tick = None;
        Ok(())
    }

    fn read(&mut self, out: &mut Vec<i16>) -> Result<Captured, AudioError> {
        self.mix_next(out)
    }

    fn stop(&mut self) {
        self.scanner = None;
        self.lead = None;
        let taps: Vec<Tap> = self
            .taps
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .drain()
            .map(|(_, tap)| tap)
            .collect();
        drop(taps);
    }

    fn set_app_filter(&mut self, filter: &AppFilter) -> bool {
        *self.filter.lock().unwrap_or_else(PoisonError::into_inner) = filter.clone();
        if let Some(thread) = self.scanner.as_ref().and_then(|s| s.thread.as_ref()) {
            thread.thread().unpark();
        }
        true
    }

    fn describe(&self) -> String {
        match &self.filter() {
            AppFilter::AllExcept(excluded) if excluded.is_empty() => {
                format!("all applications ({})", self.backend.label())
            }
            AppFilter::AllExcept(excluded) => format!(
                "all applications except {} ({})",
                excluded.join(", "),
                self.backend.label()
            ),
            AppFilter::Only(included) => format!(
                "only {} ({})",
                if included.is_empty() {
                    "no application".to_owned()
                } else {
                    included.join(", ")
                },
                self.backend.label()
            ),
        }
    }
}

impl Drop for AppMixSource {
    fn drop(&mut self) {
        self.stop();
    }
}
