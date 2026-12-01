use super::*;

pub fn stick_value(value: f32) -> i16 {
    if !value.is_finite() || value.abs() < AXIS_DEADZONE {
        return 0;
    }
    (value.clamp(-1.0, 1.0) * f32::from(i16::MAX)).round() as i16
}

pub fn trigger_value(value: f32) -> i16 {
    if !value.is_finite() || value < AXIS_DEADZONE {
        return 0;
    }
    (value.min(1.0) * f32::from(i16::MAX)).round() as i16
}

#[derive(Debug, Default)]
pub struct AxisFilter {
    pending: [Option<(i16, Instant)>; 6],
    sent: [i16; 6],
}

pub(super) fn axis_index(axis: GamepadAxis) -> usize {
    GamepadAxis::ALL
        .iter()
        .position(|a| *a == axis)
        .unwrap_or(0)
}

impl AxisFilter {
    pub fn set(&mut self, axis: GamepadAxis, value: i16) {
        self.set_at(axis, value, Instant::now());
    }

    pub fn set_at(&mut self, axis: GamepadAxis, value: i16, at: Instant) {
        let slot = &mut self.pending[axis_index(axis)];
        let first = slot.map_or(at, |(_, first)| first);
        *slot = Some((value, first));
    }

    pub fn has_pending(&self) -> bool {
        self.pending.iter().any(Option::is_some)
    }

    pub fn drain_changed(&mut self, mut f: impl FnMut(GamepadAxis, i16, Instant)) {
        for (index, slot) in self.pending.iter_mut().enumerate() {
            let Some((value, at)) = slot.take() else {
                continue;
            };
            let last = self.sent[index];
            let moved = (i32::from(value) - i32::from(last)).abs() >= AXIS_EPSILON;
            if moved || (value == 0 && last != 0) {
                self.sent[index] = value;
                f(GamepadAxis::ALL[index], value, at);
            }
        }
    }

    pub fn take_changed(&mut self) -> Vec<(GamepadAxis, i16)> {
        let mut out = Vec::new();
        self.drain_changed(|axis, value, _| out.push((axis, value)));
        out
    }

    pub fn reset(&mut self) {
        self.pending = [None; 6];
        self.sent = [0; 6];
    }
}
