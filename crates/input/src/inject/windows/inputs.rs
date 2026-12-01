use super::cursor::{target_pixel, virtual_desktop};
use super::*;

impl SendInputSink {
    pub(super) fn send(inputs: &[INPUT]) -> Result<(), InputError> {
        let sent = unsafe { SendInput(inputs, std::mem::size_of::<INPUT>() as i32) };
        if sent as usize == inputs.len() {
            Ok(())
        } else {
            Err(InputError::Backend(format!(
                "SendInput only delivered {sent} of {} events (does a window with more privileges \
                 have the focus?)",
                inputs.len()
            )))
        }
    }

    pub(super) fn keyboard(code: u16, pressed: bool) -> Result<INPUT, InputError> {
        let scancode = scancode_from_evdev(code).ok_or_else(|| {
            InputError::Backend(format!("evdev key {code} has no Windows scancode"))
        })?;
        let mut flags = KEYEVENTF_SCANCODE;
        if scancode.extended() {
            flags |= KEYEVENTF_EXTENDEDKEY;
        }
        if !pressed {
            flags |= KEYEVENTF_KEYUP;
        }
        Ok(INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VIRTUAL_KEY(0),
                    wScan: scancode.code(),
                    dwFlags: flags,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        })
    }

    pub(super) fn unicode(unit: u16, pressed: bool) -> INPUT {
        let mut flags = KEYEVENTF_UNICODE;
        if !pressed {
            flags |= KEYEVENTF_KEYUP;
        }
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VIRTUAL_KEY(0),
                    wScan: unit,
                    dwFlags: flags,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        }
    }

    pub(super) fn mouse(dx: i32, dy: i32, data: u32, flags: MOUSE_EVENT_FLAGS) -> INPUT {
        INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dx,
                    dy,
                    mouseData: data,
                    dwFlags: flags,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        }
    }

    pub(super) fn button(button: MouseButton, pressed: bool) -> INPUT {
        let (flags, data) = match (button, pressed) {
            (MouseButton::Left, true) => (MOUSEEVENTF_LEFTDOWN, 0),
            (MouseButton::Left, false) => (MOUSEEVENTF_LEFTUP, 0),
            (MouseButton::Right, true) => (MOUSEEVENTF_RIGHTDOWN, 0),
            (MouseButton::Right, false) => (MOUSEEVENTF_RIGHTUP, 0),
            (MouseButton::Middle, true) => (MOUSEEVENTF_MIDDLEDOWN, 0),
            (MouseButton::Middle, false) => (MOUSEEVENTF_MIDDLEUP, 0),
            (MouseButton::Back, true) => (MOUSEEVENTF_XDOWN, u32::from(XBUTTON1)),
            (MouseButton::Back, false) => (MOUSEEVENTF_XUP, u32::from(XBUTTON1)),
            (MouseButton::Forward, true) => (MOUSEEVENTF_XDOWN, u32::from(XBUTTON2)),
            (MouseButton::Forward, false) => (MOUSEEVENTF_XUP, u32::from(XBUTTON2)),
        };
        Self::mouse(0, 0, data, flags)
    }

    pub(super) fn absolute(x: u16, y: u16) -> INPUT {
        let (vx, vy, vw, vh) = virtual_desktop();
        let (px, py) = target_pixel(x, y);
        let to_desk = |pixel: i32, origin: i32, virtual_size: i32| {
            (f64::from(pixel - origin) * 65535.0 / f64::from((virtual_size - 1).max(1))).round()
                as i32
        };
        Self::mouse(
            to_desk(px, vx, vw),
            to_desk(py, vy, vh),
            0,
            MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK,
        )
    }
}
