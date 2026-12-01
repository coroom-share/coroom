use super::*;

impl InputSink for SendInputSink {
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
                EventClass::Gamepad(_) => run
                    .iter()
                    .filter(|event| match self.gamepad(event, guest) {
                        Ok(()) => true,
                        Err(err) => {
                            errors.push(err);
                            false
                        }
                    })
                    .count(),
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
        let (keys, buttons) = self.pressed.release_guest(guest);
        let mut inputs = Vec::with_capacity(keys.len() + buttons.len());
        let mut result = Ok(());
        for code in keys {
            self.repeat.released(code);
            match Self::keyboard(code, false) {
                Ok(input) => inputs.push(input),
                Err(err) => result = Err(err),
            }
        }
        for button in buttons {
            inputs.push(Self::button(button, false));
        }
        if !inputs.is_empty() {
            result = result.and(Self::send(&inputs));
        }
        #[cfg(feature = "windows-vhid")]
        if let Some(pads) = &mut self.pads {
            result = result.and(pads.release_guest(guest));
        }
        result
    }

    fn tick(&mut self, now: Instant) -> Option<Instant> {
        if let Some(code) = self.repeat.due(now)
            && Self::keyboard(code, true)
                .and_then(|input| Self::send(&[input]))
                .is_err()
        {
            self.repeat.clear();
        }
        self.repeat.next()
    }

    fn assign_gamepad(&mut self, slot: u8) -> Result<(), InputError> {
        #[cfg(feature = "windows-vhid")]
        {
            let pads = match &mut self.pads {
                Some(pads) => pads,
                none => none.insert(windows_vhid::open()?),
            };
            pads.assign(slot)
        }
        #[cfg(not(feature = "windows-vhid"))]
        {
            let _ = slot;
            Err(InputError::GamepadUnavailable(GAMEPAD_HELP.to_owned()))
        }
    }

    fn release_gamepad(&mut self, slot: u8) -> Result<(), InputError> {
        #[cfg(feature = "windows-vhid")]
        if let Some(pads) = &mut self.pads {
            return pads.release(slot);
        }
        let _ = slot;
        Ok(())
    }

    fn describe(&self) -> String {
        #[cfg(feature = "windows-vhid")]
        if self.pads.is_some() {
            return "SendInput and virtual gamepads (coroomvhid driver)".to_owned();
        }
        "SendInput".to_owned()
    }

    #[cfg(feature = "windows-vhid")]
    fn connect_raw(&mut self, slot: u8, device: &GamepadDevice) -> Result<(), InputError> {
        match &mut self.pads {
            Some(pads) => pads.connect_raw(slot, device),
            None => Err(InputError::NoSuchSlot(slot)),
        }
    }

    #[cfg(feature = "windows-vhid")]
    fn raw_report(&mut self, slot: u8, data: &[u8]) -> Result<(), InputError> {
        match &mut self.pads {
            Some(pads) => pads.raw_report(slot, data),
            None => Err(InputError::NoSuchSlot(slot)),
        }
    }

    #[cfg(feature = "windows-vhid")]
    fn disconnect_raw(&mut self, slot: u8) -> Result<(), InputError> {
        match &mut self.pads {
            Some(pads) => pads.disconnect_raw(slot),
            None => Ok(()),
        }
    }

    #[cfg(feature = "windows-vhid")]
    fn take_outputs(&mut self) -> Vec<(u8, Vec<u8>)> {
        self.pads
            .as_mut()
            .map(VhidGamepads::take_outputs)
            .unwrap_or_default()
    }

    #[cfg(feature = "windows-vhid")]
    fn take_rumble(&mut self) -> Vec<(u8, crate::Rumble)> {
        self.pads
            .as_mut()
            .map(VhidGamepads::take_rumble)
            .unwrap_or_default()
    }
}

impl SendInputSink {
    pub(super) fn gamepad(&mut self, event: &InputEvent, guest: GuestId) -> Result<(), InputError> {
        #[cfg(feature = "windows-vhid")]
        if let Some(pads) = &mut self.pads {
            return pads.inject(event, guest);
        }
        let _ = (event, guest);
        Err(InputError::GamepadUnavailable(GAMEPAD_HELP.to_owned()))
    }
}
