use super::*;

impl Device {
    pub(super) fn new(key: PadKey) -> Self {
        Self {
            key,
            buttons: [false; GamepadButton::ALL.len()],
            dpad_keys: [false; 4],
            dpad_hat: [false; 4],
            trigger_keys: [false; 2],
            analog_triggers: [false; 2],
            triggers: [0.0; 2],
        }
    }

    pub(super) fn dpad(&self, index: usize) -> bool {
        self.dpad_keys[index] || self.dpad_hat[index]
    }

    pub(super) fn trigger(&self, index: usize) -> f32 {
        if self.analog_triggers[index] {
            self.triggers[index]
        } else if self.trigger_keys[index] {
            1.0
        } else {
            0.0
        }
    }
}

impl AndroidPads {
    pub fn new(link: Arc<dyn PadLink>, choice: PadChoice, motors: Box<dyn AndroidMotors>) -> Self {
        Self {
            link,
            motors,
            choice,
            slot: None,
            devices: Vec::new(),
            announced: None,
            axes: AxisFilter::default(),
            rumble: None,
            declared: None,
        }
    }

    pub fn set_slot(&mut self, slot: Option<u8>) {
        self.slot = slot.filter(|slot| *slot != 0);
        self.reassign();
    }

    pub fn set_choice(&mut self, choice: PadChoice) {
        self.choice = choice;
        self.reassign();
    }

    pub fn pads(&self) -> Vec<ConnectedPad> {
        let active = self.announced.map(|(_, id)| id);
        self.devices
            .iter()
            .map(|(id, device)| ConnectedPad {
                key: device.key.clone(),
                looks: PadLooks::Gamepad,
                kind: PadKind::Converted(CONVERTED_KIND),
                active: Some(*id) == active,
            })
            .collect()
    }

    pub fn active(&self) -> Option<(u8, i32)> {
        self.announced
    }

    pub fn device_added(&mut self, device_id: i32, key: PadKey) {
        if let Some((_, device)) = self.devices.iter_mut().find(|(id, _)| *id == device_id) {
            device.key = key;
        } else {
            debug!(name = %key.name, "Android gamepad connected");
            self.devices.push((device_id, Device::new(key)));
        }
        self.reassign();
    }

    pub fn device_removed(&mut self, device_id: i32) {
        let before = self.devices.len();
        self.devices.retain(|(id, _)| *id != device_id);
        if self.devices.len() != before {
            let unplugged = self
                .announced
                .filter(|(_, id)| *id == device_id)
                .map(|(slot, _)| slot);
            self.reassign();
            if let Some(slot) = unplugged {
                self.link.unplugged(slot);
            }
        }
    }
}

impl Drop for AndroidPads {
    fn drop(&mut self) {
        if let (Some((slot, device_id)), Some(state)) = (self.announced, self.rumble.as_mut()) {
            state.stop(&mut DeviceMotors {
                motors: self.motors.as_mut(),
                device_id,
                slot,
            });
        }
    }
}

pub(super) fn button_index(button: GamepadButton) -> usize {
    GamepadButton::ALL
        .iter()
        .position(|b| *b == button)
        .unwrap_or(0)
}

pub(super) fn finite(value: f32) -> f32 {
    if value.is_finite() { value } else { 0.0 }
}
