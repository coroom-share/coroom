use std::collections::{BTreeMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use coroom_input::capture::Allowed;
use coroom_input::send::{InputSender, SenderSnapshot};
use coroom_input::{InputEvent, Rumble};
use coroom_transport::proto::control::{PAD_REASON_MAX, PadState as HostPad, display_text};
use coroom_transport::proto::hid;
use coroom_transport::proto::input::{PadData, PadNote};

use crate::latency::InputLatency;
use crate::remote::lock;

const MAX_PAD_OUTPUTS: usize = 64;

#[derive(Default)]
pub(super) struct GuestInputInner {
    allowed: Mutex<Allowed>,
    frame: Mutex<Option<(u32, u32)>>,
    report: Mutex<Option<InputLatency>>,
    pub(super) sender: Mutex<Option<InputSender>>,
    pub(super) stopped: AtomicBool,
    pub(super) pad_modes: Mutex<BTreeMap<u8, bool>>,
    pub(super) pad_outputs: Mutex<VecDeque<(u8, Vec<u8>)>>,
    pub(super) pad_rumble: Mutex<BTreeMap<u8, Rumble>>,
    pad_reports: Mutex<BTreeMap<u8, PadReport>>,
    pub(super) unplugged: AtomicBool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PadReport {
    pub state: HostPad,
    pub note: Option<PadNote>,
}

#[derive(Clone, Default)]
pub struct GuestInput {
    pub(super) inner: Arc<GuestInputInner>,
}

impl std::fmt::Debug for GuestInput {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GuestInput")
            .field("allowed", &self.allowed())
            .field("ready", &self.ready())
            .finish_non_exhaustive()
    }
}

impl GuestInput {
    pub fn send(&self, event: InputEvent) {
        if let Some(sender) = lock(&self.inner.sender).as_ref() {
            sender.send(event);
        }
    }

    pub fn ready(&self) -> bool {
        lock(&self.inner.sender).is_some()
    }

    pub fn allowed(&self) -> Allowed {
        *lock(&self.inner.allowed)
    }

    pub fn host_frame_size(&self) -> Option<(u32, u32)> {
        *lock(&self.inner.frame)
    }

    pub fn report(&self) -> Option<InputLatency> {
        *lock(&self.inner.report)
    }

    pub fn sender_stats(&self) -> Option<SenderSnapshot> {
        lock(&self.inner.sender).as_ref().map(InputSender::stats)
    }

    pub(crate) fn set_allowed(&self, allowed: Allowed) {
        lock(&self.inner.pad_rumble).retain(|slot, _| allowed.gamepad_slot == Some(*slot));
        let old = std::mem::replace(&mut *lock(&self.inner.allowed), allowed);
        if old.gamepad_slot != allowed.gamepad_slot {
            lock(&self.inner.pad_modes).clear();
            lock(&self.inner.pad_reports).clear();
        }
    }

    pub(crate) fn take_unplugged(&self) -> bool {
        self.inner.unplugged.swap(false, Ordering::AcqRel)
    }

    pub(crate) fn set_frame(&self, width: u32, height: u32) {
        *lock(&self.inner.frame) = Some((width, height));
    }

    pub(crate) fn set_report(&self, report: InputLatency) {
        *lock(&self.inner.report) = Some(report);
    }

    pub(crate) fn set_sender(&self, sender: Option<InputSender>) {
        let old = std::mem::replace(&mut *lock(&self.inner.sender), sender);
        drop(old);
        lock(&self.inner.pad_modes).clear();
        lock(&self.inner.pad_outputs).clear();
        lock(&self.inner.pad_rumble).clear();
        lock(&self.inner.pad_reports).clear();
    }

    pub fn send_pad(&self, data: PadData) {
        if let Some(sender) = lock(&self.inner.sender).as_ref() {
            sender.send_pad(data);
        }
    }

    pub(crate) fn set_pad_mode(&self, slot: u8, raw: bool) {
        lock(&self.inner.pad_modes).insert(slot, raw);
    }

    pub(crate) fn set_pad_report(&self, slot: u8, state: HostPad, note: Option<String>) {
        let clean = |text: &str| display_text(text, PAD_REASON_MAX);
        let state = match state {
            HostPad::Failed(reason) => HostPad::Failed(clean(&reason)),
            other => other,
        };
        let note = note.filter(|note| !note.trim().is_empty()).map(|note| {
            let known = PadNote::of(&note);
            if known == PadNote::Unknown {
                tracing::info!(slot, note = %clean(&note), "the host converts the gamepad");
            }
            known
        });
        lock(&self.inner.pad_reports).insert(slot, PadReport { state, note });
    }

    pub fn pad_report(&self, slot: u8) -> Option<PadReport> {
        lock(&self.inner.pad_reports).get(&slot).cloned()
    }

    pub fn pad_mode(&self, slot: u8) -> Option<bool> {
        lock(&self.inner.pad_modes).get(&slot).copied()
    }

    pub(crate) fn push_pad_output(&self, slot: u8, data: Vec<u8>) {
        if data.is_empty() || data.len() > hid::MAX_REPORT_BYTES {
            return;
        }
        let mut outputs = lock(&self.inner.pad_outputs);
        if outputs.len() >= MAX_PAD_OUTPUTS {
            outputs.pop_front();
        }
        outputs.push_back((slot, data));
    }

    pub(crate) fn set_pad_rumble(&self, slot: u8, rumble: Rumble) {
        let mut motors = lock(&self.inner.pad_rumble);
        if rumble.is_on() {
            motors.insert(slot, rumble);
        } else {
            motors.remove(&slot);
        }
    }

    pub(crate) fn stop(&self) {
        self.inner.stopped.store(true, Ordering::Release);
        self.set_sender(None);
    }
}
