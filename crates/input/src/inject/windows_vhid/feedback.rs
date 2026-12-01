use super::*;

impl<D: VhidDevice> VhidGamepads<D> {
    pub fn take_outputs(&mut self) -> Vec<(u8, Vec<u8>)> {
        let mut state = lock(&self.shared);
        let mut out = Vec::new();
        for _ in 0..64 {
            let output = match state.device.take_output() {
                Ok(Some(output)) => {
                    state.outputs_failing = false;
                    output
                }
                Ok(None) => {
                    state.outputs_failing = false;
                    break;
                }
                Err(err) => {
                    if !std::mem::replace(&mut state.outputs_failing, true) {
                        tracing::warn!(
                            "{err}: the rumble and lights of raw gamepads do not reach \
                             the guest"
                        );
                    }
                    break;
                }
            };
            if output.kind != OUTPUT_REPORT {
                continue;
            }
            let found = state.pads.iter().find_map(|(slot, pad)| match &pad.raw {
                Some(Raw::Hid(summary)) if pad.target == Target::Hid(output.pad) => {
                    Some((*slot, summary.clone()))
                }
                _ => None,
            });
            if let Some((slot, summary)) = found {
                out.push((
                    slot,
                    normalize_output(&summary, output.report_id, &output.data),
                ));
            }
        }
        out
    }

    pub fn take_rumble(&mut self) -> Vec<(u8, Rumble)> {
        let mut state = lock(&self.shared);
        let State {
            device,
            pads,
            rumble_failing,
            rumble_stops,
            ..
        } = &mut *state;
        let mut out = std::mem::take(rumble_stops);
        for (slot, pad) in pads.iter_mut() {
            let Target::Xusb(xusb) = pad.target else {
                continue;
            };
            let read = match device.xusb_rumble(xusb) {
                Ok(read) => {
                    *rumble_failing = false;
                    read
                }
                Err(err) => {
                    if !std::mem::replace(rumble_failing, true) {
                        tracing::warn!(
                            "{err}: the rumble of the Xbox 360 gamepads does not reach the guest"
                        );
                    }
                    continue;
                }
            };
            if pad.rumble_seen == Some(read.sequence) {
                continue;
            }
            pad.rumble_seen = Some(read.sequence);
            if read.rumble() != pad.rumble {
                pad.rumble = read.rumble();
                out.push((*slot, pad.rumble));
            }
        }
        out
    }
}

impl<D: VhidDevice> VhidGamepads<D> {
    pub fn inject(&mut self, event: &InputEvent, guest: GuestId) -> Result<(), InputError> {
        let slot = match *event {
            InputEvent::GamepadButton { slot, .. }
            | InputEvent::GamepadAxis { slot, .. }
            | InputEvent::GamepadConnected { slot, .. }
            | InputEvent::GamepadDisconnected { slot } => slot,
            _ => return Ok(()),
        };
        let mut state = lock(&self.shared);
        let Some(pad) = state.pads.get_mut(&slot) else {
            return Err(InputError::NoSuchSlot(slot));
        };
        pad.owner = Some(guest);
        match event {
            InputEvent::GamepadConnected { .. } => return Ok(()),
            InputEvent::GamepadDisconnected { .. } => pad.report = PadReport::neutral(),
            _ => pad.report.apply(event),
        }
        let result = state.push(slot, Instant::now());
        self.wake_if_pending(&state);
        result
    }

    pub fn release_guest(&mut self, guest: GuestId) -> Result<(), InputError> {
        let mut state = lock(&self.shared);
        let slots: Vec<u8> = state
            .pads
            .iter_mut()
            .filter(|(_, pad)| pad.owner == Some(guest))
            .map(|(slot, pad)| {
                pad.report = PadReport::neutral();
                *slot
            })
            .collect();
        let now = Instant::now();
        let mut result = Ok(());
        for slot in slots {
            result = result.and(state.push(slot, now));
        }
        self.wake_if_pending(&state);
        result
    }

    pub(super) fn wake_if_pending(&self, state: &State<D>) {
        if state
            .pads
            .values()
            .any(|pad| pad.pacer.deadline().is_some())
        {
            self.shared.wake.notify_one();
        }
    }

    pub fn assigned_slots(&self) -> Vec<u8> {
        lock(&self.shared).pads.keys().copied().collect()
    }

    pub fn targets(&self) -> BTreeMap<u8, Target> {
        lock(&self.shared)
            .pads
            .iter()
            .map(|(slot, pad)| (*slot, pad.target))
            .collect()
    }
}
