use super::*;

impl SendInputSink {
    pub(super) fn kbm_segment(
        &mut self,
        run: &[InputEvent],
        guest: GuestId,
        errors: &mut Vec<InputError>,
    ) -> usize {
        self.inputs.clear();
        self.annotated.clear();
        let mut failed = 0;
        for event in run {
            match *event {
                InputEvent::Key { code, pressed } => {
                    if !self.pressed.key(guest, code, pressed) {
                        continue;
                    }
                    match Self::keyboard(code, pressed) {
                        Ok(input) => {
                            self.inputs.push(input);
                            self.annotated.push(*event);
                        }
                        Err(err) => {
                            self.pressed.key(guest, code, !pressed);
                            errors.push(err);
                            failed += 1;
                        }
                    }
                }
                InputEvent::MouseButton { button, pressed } => {
                    if self.pressed.button(guest, button, pressed) {
                        self.inputs.push(Self::button(button, pressed));
                        self.annotated.push(*event);
                    }
                }
                InputEvent::MouseMove { dx, dy } => self.inputs.push(Self::mouse(
                    dx,
                    dy,
                    0,
                    MOUSEEVENTF_MOVE | MOUSEEVENTF_MOVE_NOCOALESCE,
                )),
                InputEvent::MouseMoveAbsolute { x, y } => self.inputs.push(Self::absolute(x, y)),
                InputEvent::Text { ch } => {
                    let mut units = [0u16; 2];
                    let units = ch.encode_utf16(&mut units);
                    for unit in units.iter() {
                        self.inputs.push(Self::unicode(*unit, true));
                    }
                    for unit in units.iter() {
                        self.inputs.push(Self::unicode(*unit, false));
                    }
                }
                InputEvent::Wheel { dx, dy } => {
                    if dy != 0 {
                        self.inputs
                            .push(Self::mouse(0, 0, dy as u32, MOUSEEVENTF_WHEEL));
                    }
                    if dx != 0 {
                        self.inputs
                            .push(Self::mouse(0, 0, dx as u32, MOUSEEVENTF_HWHEEL));
                    }
                }
                _ => {}
            }
        }
        if self.inputs.is_empty() {
            return run.len() - failed;
        }
        match Self::send(&self.inputs) {
            Ok(()) => {
                let now = Instant::now();
                for event in &self.annotated {
                    if let InputEvent::Key { code, pressed } = *event {
                        if pressed {
                            let (delay, speed) = system_key_repeat();
                            let fresh = KeyRepeat::from_windows_settings(delay, speed);
                            let (delay, interval) = fresh.timing();
                            self.repeat.set_timing(delay, interval);
                            self.repeat.pressed(code, now);
                        } else {
                            self.repeat.released(code);
                        }
                    }
                }
                run.len() - failed
            }
            Err(err) => {
                for event in self.annotated.iter().rev() {
                    match *event {
                        InputEvent::Key { code, pressed } => {
                            self.pressed.key(guest, code, !pressed);
                        }
                        InputEvent::MouseButton { button, pressed } => {
                            self.pressed.button(guest, button, !pressed);
                        }
                        _ => {}
                    }
                }
                errors.push(err);
                0
            }
        }
    }
}
