use super::{GamepadState, InputState};
use crate::input::{GamepadAxis, GamepadButton, InputEvent, MouseButton};

impl InputState {
    pub fn diff(&self, target: &InputState) -> Vec<InputEvent> {
        let mut out = Vec::new();
        let kept = self
            .gamepad
            .zip(target.gamepad)
            .filter(|(a, b)| a.slot == b.slot && a.kind == b.kind);
        for &code in &self.keys {
            if !target.key_pressed(code) {
                out.push(InputEvent::Key {
                    code,
                    pressed: false,
                });
            }
        }
        for button in MouseButton::ALL {
            if self.mouse_pressed(button) && !target.mouse_pressed(button) {
                out.push(InputEvent::MouseButton {
                    button,
                    pressed: false,
                });
            }
        }
        match (kept, self.gamepad) {
            (Some((pad, target_pad)), _) => {
                for button in GamepadButton::ALL {
                    if pad.pressed(button) && !target_pad.pressed(button) {
                        out.push(InputEvent::GamepadButton {
                            slot: pad.slot,
                            button,
                            pressed: false,
                        });
                    }
                }
            }
            (None, Some(pad)) => out.push(InputEvent::GamepadDisconnected { slot: pad.slot }),
            (None, None) => {}
        }
        for &code in &target.keys {
            if !self.key_pressed(code) {
                out.push(InputEvent::Key {
                    code,
                    pressed: true,
                });
            }
        }
        for button in MouseButton::ALL {
            if target.mouse_pressed(button) && !self.mouse_pressed(button) {
                out.push(InputEvent::MouseButton {
                    button,
                    pressed: true,
                });
            }
        }
        let (dx, dy) = (
            target.motion.0.wrapping_sub(self.motion.0),
            target.motion.1.wrapping_sub(self.motion.1),
        );
        if dx != 0 || dy != 0 {
            out.push(InputEvent::MouseMove { dx, dy });
        }
        if let Some((x, y)) = target.absolute
            && target.absolute != self.absolute
        {
            out.push(InputEvent::MouseMoveAbsolute { x, y });
        }
        let (wx, wy) = (
            target.wheel.0.wrapping_sub(self.wheel.0),
            target.wheel.1.wrapping_sub(self.wheel.1),
        );
        if wx != 0 || wy != 0 {
            out.push(InputEvent::Wheel { dx: wx, dy: wy });
        }
        if let Some(pad) = target.gamepad {
            let before = match kept {
                Some((before, _)) => before,
                None => {
                    out.push(InputEvent::GamepadConnected {
                        slot: pad.slot,
                        kind: pad.kind,
                    });
                    GamepadState::neutral(pad.slot, pad.kind)
                }
            };
            for button in GamepadButton::ALL {
                if pad.pressed(button) && !before.pressed(button) {
                    out.push(InputEvent::GamepadButton {
                        slot: pad.slot,
                        button,
                        pressed: true,
                    });
                }
            }
            for ((axis, value), old) in GamepadAxis::ALL.into_iter().zip(pad.axes).zip(before.axes)
            {
                if value != old {
                    out.push(InputEvent::GamepadAxis {
                        slot: pad.slot,
                        axis,
                        value,
                    });
                }
            }
        }
        out
    }
}
