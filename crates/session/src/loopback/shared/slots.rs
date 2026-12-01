use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use coroom_capture::Capturer;

use crate::loopback::CursorSink;

#[derive(Default)]
pub(in crate::loopback) struct CursorSinkSlot(Mutex<Option<Arc<dyn CursorSink>>>);

impl CursorSinkSlot {
    pub(in crate::loopback) fn set(&self, sink: Option<Arc<dyn CursorSink>>) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = sink;
    }

    pub(in crate::loopback) fn get(&self) -> Option<Arc<dyn CursorSink>> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl fmt::Debug for CursorSinkSlot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let set = self.0.lock().map(|slot| slot.is_some()).unwrap_or(false);
        f.debug_tuple("CursorSinkSlot").field(&set).finish()
    }
}

#[derive(Default)]
pub(crate) struct CapturerSlot(Mutex<Option<Box<dyn Capturer>>>);

impl CapturerSlot {
    pub(crate) fn put(&self, capturer: Box<dyn Capturer>) {
        let old = self
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .replace(capturer);
        if let Some(mut old) = old {
            old.stop();
        }
    }

    pub(in crate::loopback) fn take(&self) -> Option<Box<dyn Capturer>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).take()
    }
}

impl Drop for CapturerSlot {
    fn drop(&mut self) {
        if let Some(mut capturer) = self.take() {
            capturer.stop();
        }
    }
}

impl fmt::Debug for CapturerSlot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let waiting = self.0.lock().map(|slot| slot.is_some()).unwrap_or(false);
        f.debug_tuple("CapturerSlot").field(&waiting).finish()
    }
}
