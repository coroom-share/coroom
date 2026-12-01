use super::*;

impl LinuxSink {
    pub(super) fn release_guest(&mut self, guest: GuestId) -> Result<(), InputError> {
        let (keys, buttons) = self.pressed.release_guest(guest);
        let mut result = Ok(());
        if (!keys.is_empty() || !buttons.is_empty())
            && let EiBackend::Ready(ei) = &self.ei
        {
            self.kbm_scratch.clear();
            self.kbm_scratch
                .extend(keys.into_iter().map(|code| InputEvent::Key {
                    code,
                    pressed: false,
                }));
            self.kbm_scratch
                .extend(buttons.into_iter().map(|button| InputEvent::MouseButton {
                    button,
                    pressed: false,
                }));
            result = ei.inject_many(&self.kbm_scratch, &[]);
        }
        let neutral = self.pad_state.neutral_events(Some(guest), None);
        let slot_of = |event: &InputEvent| match *event {
            InputEvent::GamepadButton { slot, .. } | InputEvent::GamepadAxis { slot, .. } => {
                Some(slot)
            }
            _ => None,
        };
        let mut index = 0;
        while index < neutral.len() {
            let Some(slot) = slot_of(&neutral[index]) else {
                index += 1;
                continue;
            };
            let end = index
                + neutral[index..]
                    .iter()
                    .take_while(|event| slot_of(event) == Some(slot))
                    .count();
            if let Some(pad) = self.pads.get_mut(&slot) {
                for event in &neutral[index..end] {
                    pad.queue(event, &mut self.evdev_scratch);
                }
                result = result.and(pad.flush(&mut self.evdev_scratch));
            }
            index = end;
        }
        self.evdev_scratch.clear();
        result
    }

    pub(super) fn replace_with_raw(
        &mut self,
        slot: u8,
        device: &GamepadDevice,
    ) -> Result<(), InputError> {
        if !self.pads.contains_key(&slot) && !self.raw.contains_key(&slot) {
            return Err(InputError::NoSuchSlot(slot));
        }
        match &device.transport {
            GamepadTransport::Hid { .. } => {
                crate::hid_trace!(
                    slot,
                    replaces_raw = self.raw.contains_key(&slot),
                    name = %device.name,
                    vendor = format_args!("{:04x}", device.vendor),
                    product = format_args!("{:04x}", device.product),
                    "the guest declared a raw gamepad: its UHID is created"
                );
                let pad = RawPad::create(slot, device)?;
                self.pad_state.forget(slot);
                let old = self.pads.remove(&slot);
                self.retire(slot, old);
                self.xinput.remove(&slot);
                self.raw.insert(slot, pad);
                Ok(())
            }
            GamepadTransport::XInput => {
                let identity = PadIdentity {
                    name: device.name.clone(),
                    vendor: device.vendor,
                    product: device.product,
                    version: device.version,
                };
                let created = create_gamepad_as(&identity)?;
                self.pad_state.forget(slot);
                self.raw.remove(&slot);
                let old = self.pads.insert(slot, VirtualPad::new(created));
                self.retire(slot, old);
                self.xinput.insert(slot);
                Ok(())
            }
            GamepadTransport::Converted { reason } => Err(InputError::Unsupported(reason.clone())),
        }
    }
}
