use super::*;

impl TouchMapper {
    pub fn on_touch(
        &mut self,
        action: TouchAction,
        pointers: &[TouchPointer],
        time_ms: u64,
    ) -> Vec<InputEvent> {
        let mut out = Vec::new();
        self.expire(time_ms, &mut out);
        match action {
            TouchAction::Down => {
                if self.gesture != Gesture::Idle || !self.fingers.is_empty() {
                    self.abort(&mut out);
                }
                for pointer in pointers {
                    self.add(pointer);
                }
                let Some(first) = pointers.iter().find(|p| self.fingers.contains_key(&p.id)) else {
                    return out;
                };
                let after_tap = self.mode == TouchMode::Trackpad
                    && self.last_tap_ms.is_some_and(|up| {
                        time_ms.saturating_sub(up) <= self.config.double_tap_timeout_ms
                    });
                self.gesture = Gesture::Pending {
                    id: first.id,
                    start_ms: time_ms,
                    after_tap,
                };
                if self.mode == TouchMode::Direct {
                    let at = self.fingers[&first.id].at;
                    out.extend(self.absolute(at));
                }
            }
            TouchAction::PointerDown(id) => {
                self.update(pointers);
                if let Some(pointer) = pointers.iter().find(|p| p.id == id) {
                    self.add(pointer);
                }
                self.second_finger(id, time_ms);
            }
            TouchAction::Move => {
                self.update(pointers);
                self.advance(&mut out);
            }
            TouchAction::PointerUp(id) => {
                self.update(pointers);
                self.advance(&mut out);
                self.lift(id, time_ms, &mut out);
                self.fingers.remove(&id);
                if self.fingers.is_empty() {
                    self.gesture = Gesture::Idle;
                }
            }
            TouchAction::Up => {
                self.update(pointers);
                self.advance(&mut out);
                let lifted: Vec<i32> = self.fingers.keys().copied().collect();
                for id in lifted {
                    self.lift(id, time_ms, &mut out);
                }
                self.fingers.clear();
                self.gesture = Gesture::Idle;
            }
            TouchAction::Cancel => self.abort(&mut out),
        }
        out
    }

    pub(super) fn add(&mut self, pointer: &TouchPointer) {
        if let Some(at) = position(pointer) {
            self.fingers.insert(pointer.id, Finger { start: at, at });
        }
    }

    pub(super) fn update(&mut self, pointers: &[TouchPointer]) {
        for pointer in pointers {
            if let (Some(finger), Some(at)) = (self.fingers.get_mut(&pointer.id), position(pointer))
            {
                finger.at = at;
            }
        }
    }

    pub(super) fn second_finger(&mut self, id: i32, time_ms: u64) {
        self.gesture = match self.gesture {
            Gesture::Idle if self.fingers.len() == 1 => Gesture::Pending {
                id,
                start_ms: time_ms,
                after_tap: false,
            },
            Gesture::Pending { .. } | Gesture::Moving { held: false, .. }
                if self.fingers.len() == 2 =>
            {
                for finger in self.fingers.values_mut() {
                    finger.start = finger.at;
                }
                Gesture::TwoPending {
                    start: self.centroid(),
                    start_ms: time_ms,
                }
            }
            moving @ Gesture::Moving { held: true, .. } => moving,
            _ => Gesture::Done,
        };
    }
}
