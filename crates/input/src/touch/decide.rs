use super::*;

impl TouchMapper {
    pub(super) fn expire(&mut self, time_ms: u64, out: &mut Vec<InputEvent>) {
        let Some(deadline) = self.next_deadline() else {
            return;
        };
        let Gesture::Pending { id, .. } = self.gesture else {
            return;
        };
        if time_ms < deadline {
            return;
        }
        let Some(start) = self.fingers.get(&id).map(|finger| finger.start) else {
            return;
        };
        match self.mode {
            TouchMode::Trackpad => {
                self.press(true, out);
                self.gesture = Gesture::Moving {
                    id,
                    last: start,
                    held: true,
                };
            }
            TouchMode::Direct => {
                out.push(InputEvent::MouseButton {
                    button: MouseButton::Right,
                    pressed: true,
                });
                out.push(InputEvent::MouseButton {
                    button: MouseButton::Right,
                    pressed: false,
                });
                self.gesture = Gesture::Moving {
                    id,
                    last: start,
                    held: false,
                };
            }
        }
    }

    pub(super) fn abort(&mut self, out: &mut Vec<InputEvent>) {
        self.press(false, out);
        self.fingers.clear();
        self.gesture = Gesture::Idle;
        self.last_tap_ms = None;
        self.motion_rest = (0.0, 0.0);
        self.wheel_rest = (0.0, 0.0);
    }

    pub(super) fn press(&mut self, pressed: bool, out: &mut Vec<InputEvent>) {
        if self.left != pressed {
            self.left = pressed;
            out.push(InputEvent::MouseButton {
                button: MouseButton::Left,
                pressed,
            });
        }
    }

    pub(super) fn absolute(&self, at: (f64, f64)) -> Option<InputEvent> {
        self.video_rect().map(|rect| rect.absolute(at.0, at.1))
    }

    pub(super) fn beyond_slop(&self, from: (f64, f64), to: (f64, f64)) -> bool {
        let slop = f64::from(self.config.touch_slop);
        let (dx, dy) = (to.0 - from.0, to.1 - from.1);
        dx * dx + dy * dy > slop * slop
    }

    pub(super) fn centroid(&self) -> (f64, f64) {
        let count = self.fingers.len().max(1) as f64;
        let (x, y) = self.fingers.values().fold((0.0, 0.0), |(x, y), finger| {
            (x + finger.at.0, y + finger.at.1)
        });
        (x / count, y / count)
    }
}

pub(super) fn position(pointer: &TouchPointer) -> Option<(f64, f64)> {
    let (x, y) = (f64::from(pointer.x), f64::from(pointer.y));
    (x.is_finite() && y.is_finite()).then_some((x, y))
}
