use super::*;

pub const fn button_bit(button: GamepadButton) -> Option<u8> {
    Some(match button {
        GamepadButton::A => 0,
        GamepadButton::B => 1,
        GamepadButton::X => 2,
        GamepadButton::Y => 3,
        GamepadButton::LeftBumper => 4,
        GamepadButton::RightBumper => 5,
        GamepadButton::Back => 6,
        GamepadButton::Start => 7,
        GamepadButton::LeftStick => 8,
        GamepadButton::RightStick => 9,
        GamepadButton::Guide => 10,
        GamepadButton::DPadUp
        | GamepadButton::DPadDown
        | GamepadButton::DPadLeft
        | GamepadButton::DPadRight => return None,
    })
}

pub const fn xinput_bit(button: GamepadButton) -> u16 {
    match button {
        GamepadButton::DPadUp => 0x0001,
        GamepadButton::DPadDown => 0x0002,
        GamepadButton::DPadLeft => 0x0004,
        GamepadButton::DPadRight => 0x0008,
        GamepadButton::Start => 0x0010,
        GamepadButton::Back => 0x0020,
        GamepadButton::LeftStick => 0x0040,
        GamepadButton::RightStick => 0x0080,
        GamepadButton::LeftBumper => 0x0100,
        GamepadButton::RightBumper => 0x0200,
        GamepadButton::Guide => 0x0400,
        GamepadButton::A => 0x1000,
        GamepadButton::B => 0x2000,
        GamepadButton::X => 0x4000,
        GamepadButton::Y => 0x8000,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PadReport {
    pub(super) buttons: u16,
    pub(super) xinput: u16,
    pub(super) axes: [i16; 6],
    pub(super) dpad: [bool; 4],
}

pub(super) fn axis_index(axis: GamepadAxis) -> usize {
    match axis {
        GamepadAxis::LeftX => 0,
        GamepadAxis::LeftY => 1,
        GamepadAxis::RightX => 2,
        GamepadAxis::RightY => 3,
        GamepadAxis::LeftTrigger => 4,
        GamepadAxis::RightTrigger => 5,
    }
}

impl PadReport {
    pub fn neutral() -> Self {
        Self::default()
    }

    pub fn apply(&mut self, event: &InputEvent) {
        match *event {
            InputEvent::GamepadButton {
                button, pressed, ..
            } => self.set_button(button, pressed),
            InputEvent::GamepadAxis { axis, value, .. } => self.set_axis(axis, value),
            _ => {}
        }
    }

    pub fn set_button(&mut self, button: GamepadButton, pressed: bool) {
        let bit = xinput_bit(button);
        if pressed {
            self.xinput |= bit;
        } else {
            self.xinput &= !bit;
        }
        let dpad = match button {
            GamepadButton::DPadUp => Some(0),
            GamepadButton::DPadDown => Some(1),
            GamepadButton::DPadLeft => Some(2),
            GamepadButton::DPadRight => Some(3),
            _ => None,
        };
        if let Some(index) = dpad {
            self.dpad[index] = pressed;
        } else if let Some(bit) = button_bit(button) {
            if pressed {
                self.buttons |= 1 << bit;
            } else {
                self.buttons &= !(1 << bit);
            }
        }
    }

    pub fn set_axis(&mut self, axis: GamepadAxis, value: i16) {
        self.axes[axis_index(axis)] = value;
    }

    pub fn hat(&self) -> u8 {
        let [up, down, left, right] = self.dpad.map(i8::from);
        match (up - down, right - left) {
            (1, 0) => 0,
            (1, 1) => 1,
            (0, 1) => 2,
            (-1, 1) => 3,
            (-1, 0) => 4,
            (-1, -1) => 5,
            (0, -1) => 6,
            (1, -1) => 7,
            _ => HAT_NULL,
        }
    }

    pub fn to_bytes(&self) -> [u8; REPORT_LEN] {
        let stick = |value: i16| value.clamp(-AXIS_MAX, AXIS_MAX);
        let flipped = |value: i16| -stick(value);
        let trigger = |value: i16| value.max(0);
        let [lx, ly, rx, ry, lt, rt] = self.axes;
        let mut out = [0u8; REPORT_LEN];
        out[0] = REPORT_ID;
        out[offset::BUTTONS..offset::BUTTONS + 2].copy_from_slice(&self.buttons.to_le_bytes());
        for (at, value) in [
            (offset::X, stick(lx)),
            (offset::Y, flipped(ly)),
            (offset::RX, stick(rx)),
            (offset::RY, flipped(ry)),
            (offset::Z, trigger(lt)),
            (offset::RZ, trigger(rt)),
        ] {
            out[at..at + 2].copy_from_slice(&value.to_le_bytes());
        }
        out[offset::HAT] = self.hat();
        out
    }

    pub fn to_xusb(&self) -> XusbState {
        let [lx, ly, rx, ry, lt, rt] = self.axes;
        let trigger = |value: i16| (i32::from(value.max(0)) * 255 / i32::from(i16::MAX)) as u8;
        XusbState {
            buttons: self.xinput,
            left_trigger: trigger(lt),
            right_trigger: trigger(rt),
            thumb_lx: lx,
            thumb_ly: ly,
            thumb_rx: rx,
            thumb_ry: ry,
        }
    }
}
