use super::*;

#[test]
fn the_descriptor_is_a_gamepad_with_16_buttons_6_axes_and_a_hat() {
    let bytes = descriptor();
    assert_eq!(bytes.len(), 85, "descriptor length");
    let parsed = parse(&bytes);
    assert_eq!(
        parsed.applications,
        vec![(GENERIC_DESKTOP, 0x05)],
        "Game Pad"
    );
    assert_eq!(parsed.max_depth, 1);
    assert!(
        parsed.outputs.is_empty() && parsed.features.is_empty(),
        "the gamepad has no output (rumble) nor feature reports"
    );
    assert!(
        parsed
            .fields
            .iter()
            .all(|field| field.report_id == REPORT_ID)
    );
    let total: usize = parsed.fields.iter().map(|field| field.size).sum();
    assert_eq!(
        8 + total,
        REPORT_LEN * 8,
        "the report takes REPORT_LEN bytes"
    );

    let buttons: Vec<Field> = data_fields(&parsed)
        .into_iter()
        .filter(|field| field.usage_page == BUTTON_PAGE)
        .collect();
    assert_eq!(buttons.len(), 16);
    for (index, button) in buttons.iter().enumerate() {
        assert_eq!(button.usage, Some(index as u16 + 1));
        assert_eq!(
            (button.size, button.logical_min, button.logical_max),
            (1, 0, 1)
        );
        assert_eq!(
            button.bit,
            offset::BUTTONS * 8 + index,
            "button {}",
            index + 1
        );
    }

    for (usage, at, min) in [
        (USAGE_X, offset::X, -32767),
        (USAGE_Y, offset::Y, -32767),
        (USAGE_RX, offset::RX, -32767),
        (USAGE_RY, offset::RY, -32767),
        (USAGE_Z, offset::Z, 0),
        (USAGE_RZ, offset::RZ, 0),
    ] {
        let axis = field(&parsed, GENERIC_DESKTOP, usage);
        assert_eq!(axis.size, 16, "axis {usage:#x}");
        assert_eq!(axis.bit, at * 8, "axis {usage:#x}");
        assert_eq!(
            (axis.logical_min, axis.logical_max),
            (min, i32::from(AXIS_MAX))
        );
    }
    let axes = data_fields(&parsed)
        .iter()
        .filter(|field| field.usage_page == GENERIC_DESKTOP && field.size == 16)
        .count();
    assert_eq!(axes, 6);

    let hat = field(&parsed, GENERIC_DESKTOP, USAGE_HAT);
    assert_eq!((hat.size, hat.logical_min, hat.logical_max), (4, 0, 7));
    assert_eq!(hat.bit, offset::HAT * 8);
    assert_ne!(hat.flags & 0x40, 0, "null state");
    assert!(
        i32::from(HAT_NULL) > hat.logical_max,
        "the null is out of range"
    );
    let padding: usize = parsed
        .fields
        .iter()
        .filter(|field| field.constant())
        .map(|field| field.size)
        .sum();
    assert_eq!(padding, 4);
}

#[test]
fn the_hat_has_eight_directions_and_opposites_cancel() {
    use GamepadButton::{DPadDown, DPadLeft, DPadRight, DPadUp};
    let cases: [(&[GamepadButton], u8); 12] = [
        (&[], HAT_NULL),
        (&[DPadUp], 0),
        (&[DPadUp, DPadRight], 1),
        (&[DPadRight], 2),
        (&[DPadDown, DPadRight], 3),
        (&[DPadDown], 4),
        (&[DPadDown, DPadLeft], 5),
        (&[DPadLeft], 6),
        (&[DPadUp, DPadLeft], 7),
        (&[DPadUp, DPadDown], HAT_NULL),
        (&[DPadLeft, DPadRight], HAT_NULL),
        (&[DPadUp, DPadDown, DPadLeft], 6),
    ];
    for (pressed, hat) in cases {
        let mut report = PadReport::neutral();
        for button in pressed {
            report.set_button(*button, true);
        }
        assert_eq!(report.hat(), hat, "{pressed:?}");
    }
}
#[test]
fn the_generic_descriptor_is_the_one_of_the_driver_folder() {
    assert_eq!(
        GENERIC_DESCRIPTOR.to_vec(),
        descriptor(),
        "GENERIC_DESCRIPTOR = report_descriptor.inc"
    );
    let summary = hid::parse(&GENERIC_DESCRIPTOR).unwrap();
    assert!(summary.has_controller() && !summary.has_keyboard_or_mouse());
    assert_eq!(summary.max_input, REPORT_LEN);
    let spec = PadSpec::generic();
    assert_eq!(spec.neutral, PadReport::neutral().to_bytes().to_vec());
}
