use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};

use super::OPEN_TIMEOUT;
use super::endpoint::{Endpoint, backend};
use super::thread::run;
use crate::platform::ring::Shared;
use crate::{AudioError, AudioFormat, Render};

pub(super) struct Running {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Running {
    pub(super) fn start(
        endpoint: Endpoint,
        format: AudioFormat,
        shared: &Arc<Shared>,
        pull: Option<Render>,
    ) -> Result<Self, AudioError> {
        let stop = Arc::new(AtomicBool::new(false));
        let (ready_tx, ready_rx) = std::sync::mpsc::channel();
        let thread = {
            let (stop, shared) = (Arc::clone(&stop), Arc::clone(shared));
            thread::Builder::new()
                .name("wasapi-audio".into())
                .spawn(move || run(endpoint, format, shared, pull, stop, ready_tx))
                .map_err(|err| backend(format!("could not create the thread: {err}")))?
        };
        let mut running = Self {
            stop,
            thread: Some(thread),
        };
        match ready_rx.recv_timeout(OPEN_TIMEOUT) {
            Ok(Ok(())) => Ok(running),
            Ok(Err(err)) => {
                running.halt();
                Err(err)
            }
            Err(_) => {
                running.halt();
                Err(backend("the device did not open in time"))
            }
        }
    }

    pub(super) fn halt(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.halt();
    }
}
