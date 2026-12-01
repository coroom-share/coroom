use super::*;

impl AndroidPads {
    pub fn on_key(&mut self, device_id: i32, keycode: i32, pressed: bool, at: Instant) -> bool {
        let Some(index) = self.device_index(device_id) else {
            return false;
        };
        let device = &mut self.devices[index].1;
        let dpad = match keycode {
            keycode::KEYCODE_DPAD_UP => Some(0),
            keycode::KEYCODE_DPAD_DOWN => Some(1),
            keycode::KEYCODE_DPAD_LEFT => Some(2),
            keycode::KEYCODE_DPAD_RIGHT => Some(3),
            _ => None,
        };
        if let Some(dpad) = dpad {
            let before = device.dpad(dpad);
            device.dpad_keys[dpad] = pressed;
            let after = device.dpad(dpad);
            if before != after {
                self.button(device_id, DPAD[dpad], after, at);
            }
            return true;
        }
        let trigger = match keycode {
            keycode::KEYCODE_BUTTON_L2 => Some(0),
            keycode::KEYCODE_BUTTON_R2 => Some(1),
            _ => None,
        };
        if let Some(trigger) = trigger {
            device.trigger_keys[trigger] = pressed;
            if !device.analog_triggers[trigger] {
                let value = device.trigger(trigger);
                self.trigger_axes(device_id, at, [(trigger, value)]);
            }
            return true;
        }
        let Some(button) = pad_button(keycode) else {
            return false;
        };
        let held = &mut device.buttons[button_index(button)];
        if *held != pressed {
            *held = pressed;
            self.button(device_id, button, pressed, at);
        }
        true
    }

    pub fn on_motion(&mut self, device_id: i32, axes: &PadAxes, at: Instant) -> bool {
        let Some(index) = self.device_index(device_id) else {
            return false;
        };
        let device = &mut self.devices[index].1;
        let hat = [
            axes.hat_y < -0.5,
            axes.hat_y > 0.5,
            axes.hat_x < -0.5,
            axes.hat_x > 0.5,
        ];
        let mut changed = [None; 4];
        for (index, pressed) in hat.into_iter().enumerate() {
            let before = device.dpad(index);
            device.dpad_hat[index] = pressed;
            let after = device.dpad(index);
            if before != after {
                changed[index] = Some(after);
            }
        }
        let analog = [
            finite(axes.ltrigger).max(finite(axes.brake)),
            finite(axes.rtrigger).max(finite(axes.gas)),
        ];
        for (index, value) in analog.into_iter().enumerate() {
            if value > 0.0 {
                device.analog_triggers[index] = true;
            }
            device.triggers[index] = value;
        }
        let triggers = [(0, device.trigger(0)), (1, device.trigger(1))];
        for (index, pressed) in changed.into_iter().enumerate() {
            if let Some(pressed) = pressed {
                self.button(device_id, DPAD[index], pressed, at);
            }
        }
        if self.slot_of(device_id).is_none() {
            return true;
        }
        let sticks = [
            (GamepadAxis::LeftX, stick_value(axes.x)),
            (GamepadAxis::LeftY, stick_value(-axes.y)),
            (GamepadAxis::RightX, stick_value(axes.z)),
            (GamepadAxis::RightY, stick_value(-axes.rz)),
        ];
        for (axis, value) in sticks {
            self.axes.set_at(axis, value, at);
        }
        self.trigger_axes(device_id, at, triggers);
        true
    }

    pub fn poll(&mut self) {
        if let (Some((slot, _)), Some((declared, at))) = (self.announced, self.declared.as_mut())
            && at.elapsed() >= DECLARE_RETRY
            && !self.link.answered(slot)
        {
            *at = Instant::now();
            self.link.pad(declared.clone());
        }
        let (Some((slot, device_id)), Some(state)) = (self.announced, self.rumble.as_mut()) else {
            return;
        };
        let wanted = self.link.rumble(slot);
        state.deliver(
            &mut DeviceMotors {
                motors: self.motors.as_mut(),
                device_id,
                slot,
            },
            wanted,
        );
    }
}
