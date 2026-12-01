use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use crate::{CaptureError, CapturedFrame, CursorUpdate};

#[cfg(test)]
mod tests;

#[derive(Default)]
pub(crate) struct Mailbox {
    slot: Mutex<MailboxState>,
    changed: Condvar,
    max_fps: AtomicU32,
    shm_only: AtomicBool,
}

#[derive(Default)]
struct MailboxState {
    frame: Option<CapturedFrame>,
    error: Option<CaptureError>,
    cursor: Option<CursorUpdate>,
}

impl Mailbox {
    fn state(&self) -> MutexGuard<'_, MailboxState> {
        self.slot.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn set_max_fps(&self, max_fps: u32) {
        self.max_fps.store(max_fps.max(1), Ordering::Release);
    }

    pub(crate) fn take_max_fps(&self) -> Option<u32> {
        match self.max_fps.swap(0, Ordering::AcqRel) {
            0 => None,
            fps => Some(fps),
        }
    }

    pub(crate) fn request_shm(&self) {
        self.shm_only.store(true, Ordering::Release);
    }

    pub(crate) fn shm_only(&self) -> bool {
        self.shm_only.load(Ordering::Acquire)
    }

    pub(crate) fn put(&self, frame: CapturedFrame) {
        let mut state = self.state();
        if let Some(evicted) = state.frame.replace(frame) {
            crate::pool::recycle_frame(evicted);
        }
        self.changed.notify_one();
    }

    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub(crate) fn put_cursor(&self, update: CursorUpdate) {
        self.state().cursor = Some(update);
        self.changed.notify_one();
    }

    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub(crate) fn take_cursor(&self) -> Option<CursorUpdate> {
        self.state().cursor.take()
    }

    pub(crate) fn fail(&self, error: CaptureError) {
        self.state().error.get_or_insert(error);
        self.changed.notify_all();
    }

    pub(crate) fn take(
        &self,
        timeout: Option<Duration>,
    ) -> Result<Option<CapturedFrame>, CaptureError> {
        let deadline = timeout.map(|timeout| Instant::now() + timeout);
        let mut state = self.state();
        loop {
            if let Some(frame) = state.frame.take() {
                return Ok(Some(frame));
            }
            if let Some(error) = state.error.clone() {
                return Err(error);
            }
            if state.cursor.is_some() && deadline.is_some() {
                return Ok(None);
            }
            state = match deadline {
                None => self
                    .changed
                    .wait(state)
                    .unwrap_or_else(PoisonError::into_inner),
                Some(deadline) => {
                    let now = Instant::now();
                    if now >= deadline {
                        return Ok(None);
                    }
                    self.changed
                        .wait_timeout(state, deadline - now)
                        .unwrap_or_else(PoisonError::into_inner)
                        .0
                }
            };
        }
    }
}
