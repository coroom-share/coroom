use super::*;

impl InputSink for LinuxSink {
    fn inject(&mut self, event: &InputEvent, guest: GuestId) -> Result<(), InputError> {
        let mut errors = Vec::new();
        if self.inject_batch(std::slice::from_ref(event), guest, &mut errors) == 1 {
            Ok(())
        } else {
            Err(errors
                .pop()
                .unwrap_or_else(|| InputError::Backend("event not applied".to_owned())))
        }
    }

    fn inject_batch(
        &mut self,
        events: &[InputEvent],
        guest: GuestId,
        errors: &mut Vec<InputError>,
    ) -> usize {
        let mut applied = 0;
        let mut start = 0;
        while start < events.len() {
            let class = events[start].class();
            let end = start
                + events[start..]
                    .iter()
                    .take_while(|event| event.class() == class)
                    .count();
            let run = &events[start..end];
            applied += match class {
                EventClass::KeyboardMouse => self.kbm_batch(run, guest, errors),
                EventClass::Gamepad(slot) => self.pad_batch(slot, run, guest, errors),
                EventClass::Control => run
                    .iter()
                    .filter(|_| match self.release_all(guest) {
                        Ok(()) => true,
                        Err(err) => {
                            errors.push(err);
                            false
                        }
                    })
                    .count(),
            };
            start = end;
        }
        applied
    }

    fn release_all(&mut self, guest: GuestId) -> Result<(), InputError> {
        self.release_guest(guest)
    }

    fn assign_gamepad(&mut self, slot: u8) -> Result<(), InputError> {
        if self.pads.contains_key(&slot) {
            return Ok(());
        }
        let device = create_gamepad(slot)?;
        self.pads.insert(slot, VirtualPad::new(device));
        Ok(())
    }

    fn release_gamepad(&mut self, slot: u8) -> Result<(), InputError> {
        self.pad_state.forget(slot);
        self.xinput.remove(&slot);
        let raw = self.raw.remove(&slot).is_some();
        match self.pads.remove(&slot) {
            Some(pad) => {
                self.retire(slot, Some(pad));
                Ok(())
            }
            None if raw => Ok(()),
            None => Err(InputError::NoSuchSlot(slot)),
        }
    }

    fn connect_raw(&mut self, slot: u8, device: &GamepadDevice) -> Result<(), InputError> {
        self.replace_with_raw(slot, device)
    }

    fn raw_report(&mut self, slot: u8, data: &[u8]) -> Result<(), InputError> {
        self.raw
            .get_mut(&slot)
            .ok_or(InputError::NoSuchSlot(slot))?
            .input(data)
    }

    fn disconnect_raw(&mut self, slot: u8) -> Result<(), InputError> {
        let was_raw = self.raw.remove(&slot).is_some();
        let was_xinput = self.xinput.remove(&slot);
        if was_raw || was_xinput {
            self.pad_state.forget(slot);
            let device = create_gamepad(slot)?;
            let old = self.pads.insert(slot, VirtualPad::new(device));
            self.retire(slot, old);
        }
        Ok(())
    }

    fn take_outputs(&mut self) -> Vec<(u8, Vec<u8>)> {
        self.raw
            .iter()
            .flat_map(|(slot, pad)| pad.take_outputs().into_iter().map(|data| (*slot, data)))
            .collect()
    }

    fn take_rumble(&mut self) -> Vec<(u8, Rumble)> {
        let now = Instant::now();
        let mut out = std::mem::take(&mut self.rumble_stops);
        for (slot, pad) in &mut self.pads {
            match pad.service_ff(now) {
                Ok(Some(rumble)) => out.push((*slot, rumble)),
                Ok(None) => {}
                Err(err) if !std::mem::replace(&mut pad.ff_warned, true) => warn!(
                    "virtual gamepad of slot {slot}: {err}; its rumble does not reach the guest"
                ),
                Err(err) => debug!(slot, error = %err, "virtual gamepad rumble"),
            }
        }
        out
    }

    fn prepare(&mut self) {
        self.ei.start();
    }

    fn replace_eis(&mut self, eis: EisProvider) {
        self.pressed = PressedKeys::default();
        self.ei = EiBackend::Idle(Some(eis));
        self.ei.start();
    }

    fn host_cursor(&mut self, at: Option<(u16, u16)>) {
        if let EiBackend::Ready(input) = &self.ei {
            *lock(&input.host_cursor) = at;
        }
    }

    fn describe(&self) -> String {
        "libei (RemoteDesktop portal), uinput and UHID".to_owned()
    }
}
