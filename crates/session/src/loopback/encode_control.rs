use std::fmt;
use std::sync::atomic::{AtomicBool, AtomicU32};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use coroom_codec::Encoder;

pub(crate) const REOPEN_STEP: f64 = 0.20;

pub(crate) const REOPEN_INCREASE_PERIOD: Duration = Duration::from_secs(4);

pub(crate) const IDLE_KEYFRAME: Duration = Duration::from_millis(250);

pub(crate) type SizeListener = Box<dyn Fn((u32, u32)) + Send + Sync>;

pub(crate) struct EncodeControl {
    pub(crate) bitrate_kbps: AtomicU32,
    pub(crate) active: AtomicBool,
    pub(crate) next: Mutex<Option<Box<dyn Encoder>>>,
    size_listener: Mutex<Option<SizeListener>>,
    failure: Mutex<Option<String>>,
}

impl EncodeControl {
    pub(crate) fn new(bitrate_kbps: u32) -> Self {
        Self {
            bitrate_kbps: AtomicU32::new(bitrate_kbps),
            active: AtomicBool::new(false),
            next: Mutex::new(None),
            size_listener: Mutex::new(None),
            failure: Mutex::new(None),
        }
    }

    pub(crate) fn replace(&self, encoder: Box<dyn Encoder>) {
        *self.next.lock().unwrap_or_else(PoisonError::into_inner) = Some(encoder);
    }

    pub(crate) fn set_size_listener(&self, listener: SizeListener) {
        *self
            .size_listener
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(listener);
    }

    pub(super) fn output_size_changed(&self, size: (u32, u32)) {
        if let Some(listener) = self
            .size_listener
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_ref()
        {
            listener(size);
        }
    }

    pub(super) fn fail(&self, why: String) {
        *self.failure.lock().unwrap_or_else(PoisonError::into_inner) = Some(why);
    }

    pub(crate) fn take_failure(&self) -> Option<String> {
        self.failure
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
    }

    pub(super) fn take_next(&self) -> Option<Box<dyn Encoder>> {
        self.next
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
    }
}

impl fmt::Debug for EncodeControl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EncodeControl")
            .field("bitrate_kbps", &self.bitrate_kbps)
            .field("active", &self.active)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Default)]
pub(crate) struct BitrateGate {
    applied: Option<u32>,
    last_increase: Option<Instant>,
}

impl BitrateGate {
    pub(crate) fn decide(&mut self, target: u32, live: bool, now: Instant) -> Option<u32> {
        let Some(applied) = self.applied else {
            self.applied = Some(target);
            self.last_increase = Some(now);
            return Some(target);
        };
        if target == applied {
            return None;
        }
        let change = (f64::from(target) - f64::from(applied)).abs() / f64::from(applied.max(1));
        let apply = live
            || (change >= REOPEN_STEP
                && (target < applied
                    || self.last_increase.is_none_or(|at| {
                        now.saturating_duration_since(at) >= REOPEN_INCREASE_PERIOD
                    })));
        if !apply {
            return None;
        }
        if target > applied {
            self.last_increase = Some(now);
        }
        self.applied = Some(target);
        Some(target)
    }
}
