use super::*;

impl InputSink for RecordingSink {
    fn inject(&mut self, event: &InputEvent, guest: GuestId) -> Result<(), InputError> {
        let mut state = self.lock();
        if let crate::EventClass::Gamepad(slot) = event.class()
            && !state.slots.contains(&slot)
        {
            return Err(InputError::NoSuchSlot(slot));
        }
        state.log.push(Recorded::Event {
            guest,
            event: *event,
        });
        Ok(())
    }

    fn inject_batch(
        &mut self,
        events: &[InputEvent],
        guest: GuestId,
        errors: &mut Vec<InputError>,
    ) -> usize {
        self.lock().batches.push(events.len());
        let mut applied = 0;
        for event in events {
            match self.inject(event, guest) {
                Ok(()) => applied += 1,
                Err(err) => errors.push(err),
            }
        }
        applied
    }

    fn release_all(&mut self, guest: GuestId) -> Result<(), InputError> {
        self.lock().log.push(Recorded::ReleaseAll { guest });
        Ok(())
    }

    fn assign_gamepad(&mut self, slot: u8) -> Result<(), InputError> {
        let mut state = self.lock();
        if let Some(reason) = &state.pads_broken {
            return Err(InputError::Uinput(reason.clone()));
        }
        state.slots.insert(slot);
        state.log.push(Recorded::GamepadAssigned { slot });
        Ok(())
    }

    fn release_gamepad(&mut self, slot: u8) -> Result<(), InputError> {
        let mut state = self.lock();
        if !state.slots.remove(&slot) {
            return Err(InputError::NoSuchSlot(slot));
        }
        state.raw.remove(&slot);
        state.log.push(Recorded::GamepadReleased { slot });
        Ok(())
    }

    fn describe(&self) -> String {
        "test recorder".to_owned()
    }

    fn connect_raw(&mut self, slot: u8, device: &GamepadDevice) -> Result<(), InputError> {
        let mut state = self.lock();
        if state.raw_unsupported {
            return Err(InputError::Unsupported(
                "test sink without raw gamepads".into(),
            ));
        }
        if !state.slots.contains(&slot) {
            return Err(InputError::NoSuchSlot(slot));
        }
        state.raw.insert(slot);
        state.log.push(Recorded::RawConnected {
            slot,
            vendor: device.vendor,
            product: device.product,
            hid: matches!(device.transport, GamepadTransport::Hid { .. }),
        });
        Ok(())
    }

    fn raw_report(&mut self, slot: u8, data: &[u8]) -> Result<(), InputError> {
        let mut state = self.lock();
        if !state.raw.contains(&slot) {
            return Err(InputError::NoSuchSlot(slot));
        }
        if state.raw_reports_broken {
            return Err(InputError::Backend("UHID: Broken pipe".to_owned()));
        }
        state.log.push(Recorded::RawReport {
            slot,
            len: data.len(),
        });
        Ok(())
    }

    fn disconnect_raw(&mut self, slot: u8) -> Result<(), InputError> {
        let mut state = self.lock();
        if state.raw.remove(&slot) {
            state.log.push(Recorded::RawDisconnected { slot });
        }
        Ok(())
    }

    fn take_outputs(&mut self) -> Vec<(u8, Vec<u8>)> {
        std::mem::take(&mut self.lock().outputs)
    }

    fn take_rumble(&mut self) -> Vec<(u8, Rumble)> {
        std::mem::take(&mut self.lock().rumble)
    }
}
