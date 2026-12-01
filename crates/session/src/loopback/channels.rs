use std::sync::Arc;
use std::thread::{self, JoinHandle};

use crossbeam_channel::{Receiver, RecvTimeoutError, SendTimeoutError, Sender, TrySendError};

use super::{POLL, PipelineError, Shared};
use crate::latency::{LatencyLedger, Stage};

pub(crate) fn spawn_stage(
    shared: &Arc<Shared>,
    name: &'static str,
    body: impl FnOnce() -> Result<(), PipelineError> + Send + 'static,
) -> Result<JoinHandle<()>, PipelineError> {
    let thread_shared = Arc::clone(shared);
    thread::Builder::new()
        .name(name.to_owned())
        .spawn(move || {
            if let Err(err) = body() {
                thread_shared.finish(Some(err));
            }
        })
        .map_err(|err| {
            let err = PipelineError::Thread(format!("could not create `{name}`: {err}"));
            shared.finish(Some(err.clone()));
            err
        })
}

pub(crate) fn send_latest<T>(
    tx: &Sender<T>,
    evict: &Receiver<T>,
    mut item: T,
    ledger: &LatencyLedger,
    stage: Stage,
) -> Result<bool, ()> {
    let mut dropped = false;
    loop {
        match tx.try_send(item) {
            Ok(()) => return Ok(dropped),
            Err(TrySendError::Full(back)) => {
                item = back;
                if evict.try_recv().is_ok() {
                    ledger.record_drop(stage);
                    dropped = true;
                }
            }
            Err(TrySendError::Disconnected(_)) => return Err(()),
        }
    }
}

pub(crate) fn send_or_stop<T>(tx: &Sender<T>, mut item: T, shared: &Shared) -> Result<(), ()> {
    loop {
        match tx.send_timeout(item, POLL) {
            Ok(()) => return Ok(()),
            Err(SendTimeoutError::Timeout(back)) => {
                if shared.stopping() {
                    return Err(());
                }
                item = back;
            }
            Err(SendTimeoutError::Disconnected(_)) => return Err(()),
        }
    }
}

pub(crate) fn recv_or_stop<T>(rx: &Receiver<T>, shared: &Shared) -> Option<T> {
    loop {
        if shared.stopping() {
            return None;
        }
        match rx.recv_timeout(POLL) {
            Ok(item) => return Some(item),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return None,
        }
    }
}

pub(crate) fn recv_latest<T>(
    rx: &Receiver<T>,
    shared: &Shared,
    ledger: &LatencyLedger,
    stage: Stage,
) -> Option<T> {
    let mut item = recv_or_stop(rx, shared)?;
    while let Ok(newer) = rx.try_recv() {
        ledger.record_drop(stage);
        item = newer;
    }
    Some(item)
}
