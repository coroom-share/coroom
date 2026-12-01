use super::filter::axis_index;
use super::{stick_value, trigger_value};
use crate::{GamepadAxis, GamepadButton, InputEvent};

#[cfg(test)]
mod tests;

pub const VENDOR: u16 = 0x054c;

pub const PRODUCTS: [u16; 2] = [0x0ce6, 0x0df2];

pub const BUS_BLUETOOTH: u16 = 5;

const SHORT_REPORT: u8 = 0x01;
const BLUETOOTH_FULL_REPORT: u8 = 0x31;
const HAT_REST: u8 = 8;

pub fn is_dualsense(vendor: u16, product: u16) -> bool {
    vendor == VENDOR && PRODUCTS.contains(&product)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PadState {
    pub buttons: u16,
    pub axes: [i16; 6],
}

fn bit(button: GamepadButton) -> u16 {
    1 << GamepadButton::ALL
        .iter()
        .position(|b| *b == button)
        .unwrap_or(0)
}

fn stick(byte: u8, up_is_low: bool) -> i16 {
    let value = (f32::from(byte) - 128.0) / 127.0;
    stick_value(if up_is_low { -value } else { value })
}

impl PadState {
    pub fn pressed(&self, button: GamepadButton) -> bool {
        self.buttons & bit(button) != 0
    }

    pub fn axis(&self, axis: GamepadAxis) -> i16 {
        self.axes[axis_index(axis)]
    }

    pub fn decode(bus: u16, report: &[u8]) -> Option<PadState> {
        let bluetooth = bus == BUS_BLUETOOTH;
        let (sticks, triggers, buttons) = match (bluetooth, *report.first()?) {
            (false, SHORT_REPORT) => full(report.get(1..11)?),
            (true, BLUETOOTH_FULL_REPORT) => full(report.get(2..12)?),
            (true, SHORT_REPORT) => {
                let body = report.get(1..10)?;
                (&body[..4], &body[7..9], &body[4..7])
            }
            _ => return None,
        };
        let hat = buttons[0] & 0x0f;
        let held = [
            (buttons[0] & 0x20 != 0, GamepadButton::A),
            (buttons[0] & 0x40 != 0, GamepadButton::B),
            (buttons[0] & 0x10 != 0, GamepadButton::X),
            (buttons[0] & 0x80 != 0, GamepadButton::Y),
            (buttons[1] & 0x01 != 0, GamepadButton::LeftBumper),
            (buttons[1] & 0x02 != 0, GamepadButton::RightBumper),
            (buttons[1] & 0x10 != 0, GamepadButton::Back),
            (buttons[1] & 0x20 != 0, GamepadButton::Start),
            (buttons[2] & 0x01 != 0, GamepadButton::Guide),
            (buttons[1] & 0x40 != 0, GamepadButton::LeftStick),
            (buttons[1] & 0x80 != 0, GamepadButton::RightStick),
            (matches!(hat, 7 | 0 | 1), GamepadButton::DPadUp),
            (matches!(hat, 3..=5), GamepadButton::DPadDown),
            (matches!(hat, 5..=7), GamepadButton::DPadLeft),
            (matches!(hat, 1..=3), GamepadButton::DPadRight),
        ];
        if hat > HAT_REST {
            return None;
        }
        Some(PadState {
            buttons: held
                .into_iter()
                .filter(|(on, _)| *on)
                .fold(0, |all, (_, button)| all | bit(button)),
            axes: [
                stick(sticks[0], false),
                stick(sticks[1], true),
                stick(sticks[2], false),
                stick(sticks[3], true),
                trigger_value(f32::from(triggers[0]) / 255.0),
                trigger_value(f32::from(triggers[1]) / 255.0),
            ],
        })
    }

    pub fn changes(&self, slot: u8, next: &PadState, mut out: impl FnMut(InputEvent)) {
        for button in GamepadButton::ALL {
            let pressed = next.pressed(button);
            if pressed != self.pressed(button) {
                out(InputEvent::GamepadButton {
                    slot,
                    button,
                    pressed,
                });
            }
        }
        for axis in GamepadAxis::ALL {
            let value = next.axis(axis);
            if value != self.axis(axis) {
                out(InputEvent::GamepadAxis { slot, axis, value });
            }
        }
    }
}

fn full(body: &[u8]) -> (&[u8], &[u8], &[u8]) {
    (&body[..4], &body[4..6], &body[7..10])
}
