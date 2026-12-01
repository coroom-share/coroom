use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, SyncSender, TrySendError};
use std::thread::JoinHandle;

use coroom_codec::RawFrame;

use super::PreviewTap;

type Job = (Arc<PreviewTap>, RawFrame);

pub(crate) struct PreviewWorker {
    jobs: Option<SyncSender<Job>>,
    done: Receiver<RawFrame>,
    done_tx: mpsc::Sender<RawFrame>,
    thread: Option<JoinHandle<()>>,
}

impl PreviewWorker {
    pub(crate) fn new() -> Self {
        let (done_tx, done) = mpsc::channel();
        Self {
            jobs: None,
            done,
            done_tx,
            thread: None,
        }
    }

    pub(crate) fn offer(&mut self, tap: Arc<PreviewTap>, frame: RawFrame) -> Option<RawFrame> {
        if self.jobs.is_none() {
            let (tx, rx) = mpsc::sync_channel::<Job>(1);
            let done = self.done_tx.clone();
            match std::thread::Builder::new()
                .name("preview".into())
                .spawn(move || {
                    for (tap, frame) in rx {
                        tap.render(&frame);
                        if done.send(frame).is_err() {
                            break;
                        }
                    }
                }) {
                Ok(handle) => {
                    self.thread = Some(handle);
                    self.jobs = Some(tx);
                }
                Err(err) => {
                    tracing::warn!(error = %err, "no preview thread; downscaling here");
                    tap.render(&frame);
                    return Some(frame);
                }
            }
        }
        match self.jobs.as_ref()?.try_send((tap, frame)) {
            Ok(()) => None,
            Err(TrySendError::Full((_, frame)) | TrySendError::Disconnected((_, frame))) => {
                Some(frame)
            }
        }
    }

    pub(crate) fn returned(&self) -> Vec<RawFrame> {
        self.done.try_iter().collect()
    }
}

impl Drop for PreviewWorker {
    fn drop(&mut self) {
        self.jobs = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}
