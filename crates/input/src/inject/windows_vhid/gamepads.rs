use super::*;

pub struct VhidGamepads<D: VhidDevice> {
    pub(super) shared: Arc<Shared<D>>,
    pub(super) flusher: Option<JoinHandle<()>>,
}

impl<D: VhidDevice> fmt::Debug for VhidGamepads<D> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VhidGamepads")
            .field("slots", &self.assigned_slots())
            .finish_non_exhaustive()
    }
}

impl<D: VhidDevice> VhidGamepads<D> {
    pub fn with_device(device: D) -> Result<Self, InputError> {
        Self::with_keepalive(device, KEEPALIVE_INTERVAL)
    }

    pub(super) fn with_keepalive(device: D, keepalive: Duration) -> Result<Self, InputError> {
        let shared = Arc::new(Shared {
            state: Mutex::new(State {
                device,
                pads: BTreeMap::new(),
                keepalive,
                stop: false,
                outputs_failing: false,
                rumble_failing: false,
                rumble_stops: Vec::new(),
            }),
            wake: Condvar::new(),
        });
        let worker = Arc::clone(&shared);
        let flusher = std::thread::Builder::new()
            .name("coroom-vhid".to_owned())
            .spawn(move || flush_loop(&worker))
            .map_err(|err| {
                InputError::Backend(format!(
                    "virtual gamepad: could not create the report thread: {err}"
                ))
            })?;
        Ok(Self {
            shared,
            flusher: Some(flusher),
        })
    }

    pub fn assign(&mut self, slot: u8) -> Result<(), InputError> {
        driver_pad(slot)?;
        let mut state = lock(&self.shared);
        if state.pads.contains_key(&slot) {
            return Ok(());
        }
        let target = state.open_target(slot, (XBOX360_VENDOR, XBOX360_PRODUCT))?;
        state.pads.insert(slot, Pad::new(target));
        let result = state.push(slot, Instant::now());
        if result.is_err() {
            state.pads.remove(&slot);
            let _ = state.close_target(target);
        }
        self.shared.wake.notify_one();
        result
    }

    pub fn release(&mut self, slot: u8) -> Result<(), InputError> {
        let mut state = lock(&self.shared);
        let Some(pad) = state.take_pad(slot) else {
            return Err(InputError::NoSuchSlot(slot));
        };
        state.close_target(pad.target)
    }
}

impl<D: VhidDevice> Drop for VhidGamepads<D> {
    fn drop(&mut self) {
        lock(&self.shared).stop = true;
        self.shared.wake.notify_one();
        if let Some(flusher) = self.flusher.take() {
            let _ = flusher.join();
        }
    }
}

pub(super) fn flush_loop<D: VhidDevice>(shared: &Shared<D>) {
    let mut state = lock(shared);
    loop {
        if state.stop {
            return;
        }
        let next = state.flush_due(Instant::now());
        state = match next {
            None => shared
                .wake
                .wait(state)
                .unwrap_or_else(PoisonError::into_inner),
            Some(deadline) => {
                let timeout = deadline.saturating_duration_since(Instant::now());
                shared
                    .wake
                    .wait_timeout(state, timeout)
                    .map_or_else(|err| err.into_inner().0, |(guard, _)| guard)
            }
        };
    }
}
