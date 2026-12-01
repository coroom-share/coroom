use super::*;

#[test]
fn the_report_follows_the_descriptor() {
    let parsed = parse(&descriptor());
    let neutral = PadReport::neutral().to_bytes();
    assert_eq!(
        neutral,
        [1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, HAT_NULL],
        "rest: sticks centred, triggers at 0 and null hat"
    );

    for button in GamepadButton::ALL {
        let mut report = PadReport::neutral();
        report.set_button(button, true);
        let mut expected = neutral;
        match button_bit(button) {
            Some(bit) => {
                let usage = u16::from(bit) + 1;
                put(&mut expected, field(&parsed, BUTTON_PAGE, usage), 1);
            }
            None => {
                let hat = match button {
                    GamepadButton::DPadUp => 0,
                    GamepadButton::DPadRight => 2,
                    GamepadButton::DPadDown => 4,
                    _ => 6,
                };
                put(
                    &mut expected,
                    field(&parsed, GENERIC_DESKTOP, USAGE_HAT),
                    hat,
                );
            }
        }
        assert_eq!(report.to_bytes(), expected, "{button:?}");
    }

    let mut report = PadReport::neutral();
    report.set_button(GamepadButton::A, true);
    assert_eq!(
        report.to_bytes()[1..3],
        [0x01, 0x00],
        "A = button 1 = bit 0 of byte 1"
    );
    report.set_button(GamepadButton::Guide, true);
    assert_eq!(
        report.to_bytes()[1..3],
        [0x01, 0x04],
        "Guide = button 11 = bit 2 of byte 2"
    );
    report.set_axis(GamepadAxis::LeftX, i16::MAX);
    report.set_axis(GamepadAxis::LeftY, i16::MAX);
    report.set_axis(GamepadAxis::RightY, i16::MIN);
    report.set_axis(GamepadAxis::LeftTrigger, i16::MAX);
    report.set_axis(GamepadAxis::RightTrigger, -5);
    report.set_button(GamepadButton::DPadUp, true);
    report.set_button(GamepadButton::DPadRight, true);
    assert_eq!(
        report.to_bytes(),
        [
            0x01, 0x01, 0x04, 0xFF, 0x7F, 0x01, 0x80, 0x00, 0x00, 0xFF, 0x7F, 0xFF, 0x7F, 0x00,
            0x00, 0x01,
        ]
    );

    let mut seed = 0x2545_F491_u32;
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed
    };
    for _ in 0..2000 {
        let mut report = PadReport::neutral();
        for button in GamepadButton::ALL {
            report.set_button(button, next() & 1 == 1);
        }
        for axis in GamepadAxis::ALL {
            report.set_axis(axis, next() as i16);
        }
        let mut expected = [0u8; REPORT_LEN];
        expected[0] = REPORT_ID;
        for button in GamepadButton::ALL {
            if let Some(bit) = button_bit(button) {
                let pressed = report.buttons & (1 << bit) != 0;
                let usage = u16::from(bit) + 1;
                put(
                    &mut expected,
                    field(&parsed, BUTTON_PAGE, usage),
                    i32::from(pressed),
                );
            }
        }
        for axis in GamepadAxis::ALL {
            let value = i32::from(report.axes[axis_index(axis)]);
            let (usage, wire) = match axis {
                GamepadAxis::LeftX => (USAGE_X, value.clamp(-32767, 32767)),
                GamepadAxis::LeftY => (USAGE_Y, -value.clamp(-32767, 32767)),
                GamepadAxis::RightX => (USAGE_RX, value.clamp(-32767, 32767)),
                GamepadAxis::RightY => (USAGE_RY, -value.clamp(-32767, 32767)),
                GamepadAxis::LeftTrigger => (USAGE_Z, value.max(0)),
                GamepadAxis::RightTrigger => (USAGE_RZ, value.max(0)),
            };
            put(&mut expected, field(&parsed, GENERIC_DESKTOP, usage), wire);
        }
        let hat = field(&parsed, GENERIC_DESKTOP, USAGE_HAT);
        put(&mut expected, hat, i32::from(report.hat()));
        assert_eq!(report.to_bytes(), expected, "{report:?}");
    }
}
