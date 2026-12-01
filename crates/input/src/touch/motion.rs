use super::*;

impl TouchMapper {
    pub(super) fn advance(&mut self, out: &mut Vec<InputEvent>) {
        if let Gesture::Pending { id, after_tap, .. } = self.gesture {
            let Some(finger) = self.fingers.get(&id).copied() else {
                return;
            };
            if !self.beyond_slop(finger.start, finger.at) {
                return;
            }
            let held = match self.mode {
                TouchMode::Trackpad => after_tap,
                TouchMode::Direct => true,
            };
            if held {
                self.press(true, out);
            }
            self.gesture = Gesture::Moving {
                id,
                last: finger.start,
                held,
            };
        }
        if let Gesture::TwoPending { start, .. } = self.gesture {
            if self.beyond_slop(start, self.centroid()) {
                self.gesture = Gesture::Scrolling { last: start };
            } else if self
                .fingers
                .values()
                .any(|finger| self.beyond_slop(finger.start, finger.at))
            {
                self.gesture = Gesture::Done;
            }
        }
        match self.gesture {
            Gesture::Moving { id, last, held } => {
                let Some(at) = self.fingers.get(&id).map(|finger| finger.at) else {
                    return;
                };
                if at == last {
                    return;
                }
                self.gesture = Gesture::Moving { id, last: at, held };
                match self.mode {
                    TouchMode::Trackpad => {
                        let scale = self.host_scale() * self.config.sensitivity;
                        let dx = whole(&mut self.motion_rest.0, (at.0 - last.0) * scale);
                        let dy = whole(&mut self.motion_rest.1, (at.1 - last.1) * scale);
                        if dx != 0 || dy != 0 {
                            out.push(InputEvent::MouseMove { dx, dy });
                        }
                    }
                    TouchMode::Direct => out.extend(self.absolute(at)),
                }
            }
            Gesture::Scrolling { last } => {
                let at = self.centroid();
                self.gesture = Gesture::Scrolling { last: at };
                let notch = self.host_scale() / WHEEL_PIXELS_PER_NOTCH * f64::from(WHEEL_NOTCH);
                let dx = whole(&mut self.wheel_rest.0, -(at.0 - last.0) * notch);
                let dy = whole(&mut self.wheel_rest.1, (at.1 - last.1) * notch);
                if dx != 0 || dy != 0 {
                    out.push(InputEvent::Wheel { dx, dy });
                }
            }
            _ => {}
        }
    }

    pub(super) fn lift(&mut self, id: i32, time_ms: u64, out: &mut Vec<InputEvent>) {
        match self.gesture {
            Gesture::Pending {
                id: pending,
                start_ms,
                ..
            } if pending == id => {
                if time_ms.saturating_sub(start_ms) < self.config.long_press_timeout_ms {
                    self.press(true, out);
                    self.press(false, out);
                    self.last_tap_ms = Some(time_ms);
                }
                self.gesture = Gesture::Done;
            }
            Gesture::Moving {
                id: moving, held, ..
            } if moving == id => {
                if held {
                    self.press(false, out);
                }
                self.gesture = Gesture::Done;
            }
            Gesture::TwoPending { start_ms, .. } => {
                if time_ms.saturating_sub(start_ms) < self.config.long_press_timeout_ms {
                    out.push(InputEvent::MouseButton {
                        button: MouseButton::Right,
                        pressed: true,
                    });
                    out.push(InputEvent::MouseButton {
                        button: MouseButton::Right,
                        pressed: false,
                    });
                }
                self.gesture = Gesture::Done;
            }
            Gesture::Scrolling { .. } => self.gesture = Gesture::Done,
            _ => {}
        }
    }
}
