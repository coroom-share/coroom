use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::thread::JoinHandle;
use std::time::Instant;

use pipewire as pw;

use super::diag::StreamDiag;
use super::{FIRST_FRAME_TIMEOUT, backend};
use crate::CaptureError;
use crate::mailbox::Mailbox;

pub(super) struct Running {
    pub(super) quit: pw::channel::Sender<()>,
    pub(super) renegotiate: pw::channel::Sender<()>,
    pub(super) stream_thread: JoinHandle<()>,
    pub(super) portal_stop: tokio::sync::oneshot::Sender<()>,
    pub(super) portal_thread: JoinHandle<()>,
    pub(super) mailbox: Arc<Mailbox>,
    pub(super) diag: Arc<StreamDiag>,
    pub(super) started: Instant,
    pub(super) delivered: bool,
    pub(super) quiet_source_noted: bool,
}

impl Running {
    pub(super) fn first_frame_watchdog(&mut self) -> Option<CaptureError> {
        if self.delivered || self.started.elapsed() < FIRST_FRAME_TIMEOUT {
            return None;
        }
        let streaming = self.diag.streaming.load(Ordering::Relaxed);
        let buffers = self.diag.buffers.load(Ordering::Relaxed);
        if streaming && buffers > 0 {
            if !self.quiet_source_noted {
                self.quiet_source_noted = true;
                tracing::info!(
                    summary = %self.diag.summary(),
                    "PipeWire: stream running without frames for {} s; the source does not \
                     repaint (hidden or unchanged window?); still waiting",
                    FIRST_FRAME_TIMEOUT.as_secs()
                );
            }
            return None;
        }
        let err = backend(format!(
            "PipeWire delivered no frame in {} s ({})",
            FIRST_FRAME_TIMEOUT.as_secs(),
            self.diag.summary()
        ));
        tracing::warn!(%err, "capture without frames");
        self.mailbox.fail(err.clone());
        Some(err)
    }
}
