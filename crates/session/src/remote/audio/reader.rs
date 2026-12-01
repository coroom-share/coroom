use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use bytes::Bytes;
use coroom_transport::PeerConnection;

use super::super::Core;
use super::realtime;

const READER_POLL: Duration = Duration::from_millis(100);

pub(crate) struct AudioReader {
    stop: Arc<AtomicBool>,
}

impl AudioReader {
    pub(crate) fn spawn(
        core: &Arc<Core>,
        connection: PeerConnection,
        mut handle: impl FnMut(Bytes) + Send + 'static,
    ) -> Result<Self, String> {
        let stop = Arc::new(AtomicBool::new(false));
        let (thread_stop, shared) = (Arc::clone(&stop), Arc::clone(&core.shared));
        std::thread::Builder::new()
            .name("audio-net".into())
            .spawn(move || {
                realtime("audio-net");
                while !thread_stop.load(Ordering::Acquire) && !shared.stopping() {
                    match connection.read_audio_datagram_blocking(READER_POLL) {
                        Ok(Some(datagram)) => handle(datagram),
                        Ok(None) => {}
                        Err(_) => break,
                    }
                }
            })
            .map_err(|err| format!("could not create `audio-net`: {err}"))?;
        Ok(Self { stop })
    }

    pub(crate) fn stop(&self) {
        self.stop.store(true, Ordering::Release);
    }
}
