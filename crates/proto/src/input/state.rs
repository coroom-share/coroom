use serde::{Deserialize, Serialize};

use super::{
    GamepadButton, GamepadKind, InputEvent, InputWireError, MAX_PRESSED_KEYS, MouseButton,
};

mod diff;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct GamepadState {
    pub slot: u8,
    pub kind: GamepadKind,
    pub buttons: u16,
    pub axes: [i16; 6],
}

impl GamepadState {
    pub const fn neutral(slot: u8, kind: GamepadKind) -> Self {
        Self {
            slot,
            kind,
            buttons: 0,
            axes: [0; 6],
        }
    }

    pub fn pressed(&self, button: GamepadButton) -> bool {
        self.buttons & button.bit() != 0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub struct InputState {
    pub keys: Vec<u16>,
    pub buttons: u8,
    pub motion: (i32, i32),
    pub wheel: (i32, i32),
    pub absolute: Option<(u16, u16)>,
    pub gamepad: Option<GamepadState>,
}

impl InputState {
    pub fn apply(&mut self, event: &InputEvent) {
        match *event {
            InputEvent::Key { code, pressed } => match (self.keys.binary_search(&code), pressed) {
                (Err(at), true) if self.keys.len() < MAX_PRESSED_KEYS => self.keys.insert(at, code),
                (Ok(at), false) => {
                    self.keys.remove(at);
                }
                _ => {}
            },
            InputEvent::MouseButton { button, pressed } => {
                if pressed {
                    self.buttons |= button.bit();
                } else {
                    self.buttons &= !button.bit();
                }
            }
            InputEvent::MouseMove { dx, dy } => {
                self.motion = (
                    self.motion.0.wrapping_add(dx),
                    self.motion.1.wrapping_add(dy),
                );
            }
            InputEvent::MouseMoveAbsolute { x, y } => self.absolute = Some((x, y)),
            InputEvent::Wheel { dx, dy } => {
                self.wheel = (self.wheel.0.wrapping_add(dx), self.wheel.1.wrapping_add(dy));
            }
            InputEvent::GamepadConnected { slot, kind } => {
                self.gamepad = Some(GamepadState::neutral(slot, kind));
            }
            InputEvent::GamepadDisconnected { slot } => {
                if self.gamepad.is_some_and(|pad| pad.slot == slot) {
                    self.gamepad = None;
                }
            }
            InputEvent::GamepadButton {
                slot,
                button,
                pressed,
            } => {
                if let Some(pad) = self.pad_mut(slot) {
                    if pressed {
                        pad.buttons |= button.bit();
                    } else {
                        pad.buttons &= !button.bit();
                    }
                }
            }
            InputEvent::GamepadAxis { slot, axis, value } => {
                if let Some(pad) = self.pad_mut(slot) {
                    pad.axes[axis as usize] = value;
                }
            }
            InputEvent::ReleaseAll => self.release_all(),
            InputEvent::Text { .. } => {}
        }
    }

    fn pad_mut(&mut self, slot: u8) -> Option<&mut GamepadState> {
        self.gamepad.as_mut().filter(|pad| pad.slot == slot)
    }

    pub fn release_all(&mut self) {
        self.keys.clear();
        self.buttons = 0;
        if let Some(pad) = self.gamepad.as_mut() {
            pad.buttons = 0;
            pad.axes = [0; 6];
        }
    }

    pub fn key_pressed(&self, code: u16) -> bool {
        self.keys.binary_search(&code).is_ok()
    }

    pub fn mouse_pressed(&self, button: MouseButton) -> bool {
        self.buttons & button.bit() != 0
    }

    pub fn any_pressed(&self) -> bool {
        !self.keys.is_empty()
            || self.buttons != 0
            || self
                .gamepad
                .is_some_and(|pad| pad.buttons != 0 || pad.axes != [0; 6])
    }

    pub fn check(&self) -> Result<(), InputWireError> {
        if self.keys.len() > MAX_PRESSED_KEYS {
            return Err(InputWireError::TooManyKeys(self.keys.len()));
        }
        if self.keys.windows(2).any(|pair| pair[0] >= pair[1]) {
            return Err(InputWireError::Postcard(
                "the state keys are not sorted".to_owned(),
            ));
        }
        Ok(())
    }
}
