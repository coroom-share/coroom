use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Recorded {
    Event {
        guest: GuestId,
        event: InputEvent,
    },
    ReleaseAll {
        guest: GuestId,
    },
    GamepadAssigned {
        slot: u8,
    },
    GamepadReleased {
        slot: u8,
    },
    RawConnected {
        slot: u8,
        vendor: u16,
        product: u16,
        hid: bool,
    },
    RawReport {
        slot: u8,
        len: usize,
    },
    RawDisconnected {
        slot: u8,
    },
}

#[derive(Debug, Default)]
pub(super) struct RecordingState {
    pub(super) log: Vec<Recorded>,
    pub(super) slots: BTreeSet<u8>,
    pub(super) raw: BTreeSet<u8>,
    pub(super) raw_unsupported: bool,
    pub(super) pads_broken: Option<String>,
    pub(super) raw_reports_broken: bool,
    pub(super) outputs: Vec<(u8, Vec<u8>)>,
    pub(super) rumble: Vec<(u8, Rumble)>,
    pub(super) batches: Vec<usize>,
}

#[derive(Debug, Clone, Default)]
pub struct RecordingSink {
    pub(super) state: Arc<Mutex<RecordingState>>,
}

impl RecordingSink {
    pub fn new() -> Self {
        Self::default()
    }

    pub(super) fn lock(&self) -> MutexGuard<'_, RecordingState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn log(&self) -> Vec<Recorded> {
        self.lock().log.clone()
    }

    pub fn len(&self) -> usize {
        self.lock().log.len()
    }

    pub fn is_empty(&self) -> bool {
        self.lock().log.is_empty()
    }

    pub fn events_of(&self, guest: GuestId) -> Vec<InputEvent> {
        self.lock()
            .log
            .iter()
            .filter_map(|entry| match entry {
                Recorded::Event { guest: g, event } if *g == guest => Some(*event),
                _ => None,
            })
            .collect()
    }

    pub fn assigned_slots(&self) -> Vec<u8> {
        self.lock().slots.iter().copied().collect()
    }

    pub fn raw_slots(&self) -> Vec<u8> {
        self.lock().raw.iter().copied().collect()
    }

    pub fn batch_sizes(&self) -> Vec<usize> {
        self.lock().batches.clone()
    }

    pub fn without_raw(self) -> Self {
        self.lock().raw_unsupported = true;
        self
    }

    pub fn break_pads(&self, reason: &str) {
        self.lock().pads_broken = Some(reason.to_owned());
    }

    pub fn fix_pads(&self) {
        self.lock().pads_broken = None;
    }

    pub fn break_raw_reports(&self) {
        self.lock().raw_reports_broken = true;
    }

    pub fn push_output(&self, slot: u8, data: Vec<u8>) {
        self.lock().outputs.push((slot, data));
    }

    pub fn push_rumble(&self, slot: u8, rumble: Rumble) {
        self.lock().rumble.push((slot, rumble));
    }

    pub fn wait_for(&self, timeout: Duration, condition: impl Fn(&[Recorded]) -> bool) -> bool {
        let deadline = Instant::now() + timeout;
        loop {
            if condition(&self.lock().log) {
                return true;
            }
            if Instant::now() >= deadline {
                return false;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}
