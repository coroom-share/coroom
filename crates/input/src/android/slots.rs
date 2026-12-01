use super::*;

impl AndroidPads {
    pub(super) fn device_index(&self, device_id: i32) -> Option<usize> {
        self.devices.iter().position(|(id, _)| *id == device_id)
    }

    pub(super) fn slot_of(&self, device_id: i32) -> Option<u8> {
        self.announced
            .filter(|(_, id)| *id == device_id)
            .map(|(slot, _)| slot)
    }

    pub(super) fn button(&self, device_id: i32, button: GamepadButton, pressed: bool, at: Instant) {
        if let Some(slot) = self.slot_of(device_id) {
            self.link.event_at(
                InputEvent::GamepadButton {
                    slot,
                    button,
                    pressed,
                },
                at,
            );
        }
    }

    pub(super) fn trigger_axes(
        &mut self,
        device_id: i32,
        at: Instant,
        triggers: impl IntoIterator<Item = (usize, f32)>,
    ) {
        let Some(slot) = self.slot_of(device_id) else {
            return;
        };
        for (index, value) in triggers {
            let axis = [GamepadAxis::LeftTrigger, GamepadAxis::RightTrigger][index];
            self.axes.set_at(axis, trigger_value(value), at);
        }
        let link = &self.link;
        self.axes.drain_changed(|axis, value, at| {
            link.event_at(InputEvent::GamepadAxis { slot, axis, value }, at);
        });
    }

    pub(super) fn reassign(&mut self) {
        let active = pick_index(
            &self.choice,
            self.devices
                .iter()
                .map(|(_, d)| (&d.key, PadLooks::Gamepad)),
        )
        .map(|index| &self.devices[index]);
        let wanted = self.slot.zip(active.map(|(id, _)| *id));
        let key = active.map(|(_, device)| device.key.clone());
        if wanted == self.announced {
            return;
        }
        if let Some((old, old_id)) = self.announced.take() {
            self.link
                .event(InputEvent::GamepadDisconnected { slot: old });
            if let Some(mut state) = self.rumble.take() {
                state.stop(&mut DeviceMotors {
                    motors: self.motors.as_mut(),
                    device_id: old_id,
                    slot: old,
                });
            }
        }
        self.axes.reset();
        self.declared = None;
        if let (Some((slot, _)), Some(key)) = (wanted, key) {
            self.link.event(InputEvent::GamepadConnected {
                slot,
                kind: GamepadKind::Xbox,
            });
            let declared = PadData::Device {
                slot,
                device: GamepadDevice {
                    name: key.name.clone(),
                    vendor: key.vendor,
                    product: key.product,
                    version: 0,
                    bus: 3,
                    transport: GamepadTransport::Converted {
                        reason: CONVERTED_REASON.to_owned(),
                    },
                },
            };
            self.link.pad(declared.clone());
            self.declared = Some((declared, Instant::now()));
            self.rumble = Some(PadRumble::new(&key.name, RUMBLE_HELP));
        }
        self.announced = wanted;
    }
}
