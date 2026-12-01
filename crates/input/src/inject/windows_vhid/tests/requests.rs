use super::*;

#[test]
fn requests_follow_the_header_structures() {
    let spec = PadSpec {
        vendor: 0x2DC8,
        product: 0x6012,
        version: 0x0114,
        descriptor: vec![0x05, 0x01, 0x09, 0x05, 0xA1, 0x01, 0xC0],
        neutral: vec![1, 2],
        features: vec![vec![3, 9, 9], vec![4]],
    };
    let request = create_request(5, &spec).unwrap();
    assert_eq!(
        request[..size::CREATE],
        [
            5, 0, 0xC8, 0x2D, 0x12, 0x60, 0x14, 0x01, 7, 0, 2, 0, 8, 0, 0, 0,
        ]
    );
    assert_eq!(request[size::CREATE..size::CREATE + 7], spec.descriptor);
    assert_eq!(request[size::CREATE + 7..size::CREATE + 9], [1, 2]);
    assert_eq!(request[size::CREATE + 9..], [3, 0, 3, 9, 9, 1, 0, 4]);
    assert!(create_request(8, &spec).is_err(), "eight gamepads, 0 to 7");
    let mut empty = spec.clone();
    empty.descriptor.clear();
    assert!(create_request(0, &empty).is_err());
    let mut many = spec.clone();
    many.features = vec![vec![1]; MAX_FEATURES + 1];
    assert!(create_request(0, &many).is_err());

    assert_eq!(input_request(2, &[1, 2, 3]).unwrap(), [2, 0, 3, 0, 1, 2, 3]);
    assert!(input_request(2, &[]).is_err());
    assert!(input_request(2, &[0; MAX_REPORT + 1]).is_err());

    assert_eq!(parse_output(&[]), Ok(None));
    assert_eq!(
        parse_output(&[3, OUTPUT_REPORT, 5, 0, 2, 0, 0, 0, 0xAA, 0xBB]),
        Ok(Some(DriverOutput {
            pad: 3,
            kind: OUTPUT_REPORT,
            report_id: 5,
            data: vec![0xAA, 0xBB],
        }))
    );
    assert!(parse_output(&[3, 1, 5, 0, 9, 0, 0, 0, 0xAA]).is_err());
    assert!(parse_output(&[8, 1, 5, 0, 0, 0, 0, 0]).is_err());

    let info = DriverInfo::parse(&[4, 0, 0, 0, KIND_XUSB, 2, 1, 0]).unwrap();
    assert_eq!(
        info,
        DriverInfo {
            protocol: 4,
            kind: KIND_XUSB,
            slot: 2,
            active: 1
        }
    );
    assert_eq!(info.check(), Ok(()));
    let older = DriverInfo::parse(&[3, 0, 0, 0, 0, 0, 0, 0]).unwrap();
    assert!(
        matches!(older.check(), Err(InputError::GamepadUnavailable(text)) if text.contains("version 3"))
    );
    assert!(
        DriverInfo::parse(&[4, 0, 0, 0, KIND_XUSB, 4, 0, 0])
            .unwrap()
            .check()
            .is_err()
    );
    assert!(DriverInfo::parse(&[3, 0, 0]).is_err());

    let InputError::GamepadUnavailable(text) = not_installed_error() else {
        panic!()
    };
    assert!(text.contains("drivers/windows-vhid/README.md"), "{text}");
    let InputError::Backend(text) = driver_error(DriverOp::Open, None, Some(5), "x") else {
        panic!()
    };
    assert!(text.contains("another program"), "{text}");
    let InputError::Backend(text) = driver_error(DriverOp::Create, Some(3), Some(50), "x") else {
        panic!()
    };
    assert!(
        text.contains("slot 3") && text.contains("descriptor"),
        "{text}"
    );
}

#[test]
fn xinput_state_follows_the_xinput_gamepad_layout() {
    let mut report = PadReport::neutral();
    assert_eq!(report.to_xusb().to_bytes(), [0; size::XUSB_STATE]);
    for button in GamepadButton::ALL {
        let mut one = PadReport::neutral();
        one.set_button(button, true);
        assert_eq!(one.to_xusb().buttons, xinput_bit(button), "{button:?}");
    }
    let bits: u16 = GamepadButton::ALL.iter().map(|b| xinput_bit(*b)).sum();
    assert_eq!(bits, 0xF7FF, "every XInput button, each on its bit");

    report.set_button(GamepadButton::A, true);
    report.set_button(GamepadButton::DPadLeft, true);
    report.set_axis(GamepadAxis::LeftX, -100);
    report.set_axis(GamepadAxis::LeftY, i16::MAX);
    report.set_axis(GamepadAxis::RightY, i16::MIN);
    report.set_axis(GamepadAxis::LeftTrigger, i16::MAX);
    report.set_axis(GamepadAxis::RightTrigger, -3);
    assert_eq!(
        report.to_xusb().to_bytes(),
        [
            0x04, 0x10, 0xFF, 0x00, 0x9C, 0xFF, 0xFF, 0x7F, 0x00, 0x00, 0x00, 0x80,
        ]
    );
}

#[test]
fn outputs_get_their_report_id_as_hidraw_writes_them() {
    let numbered = HidSummary {
        report_ids: true,
        max_output: 48,
        ..HidSummary::default()
    };
    assert_eq!(normalize_output(&numbered, 2, &[2, 9, 9]), vec![2, 9, 9]);
    assert_eq!(normalize_output(&numbered, 2, &[9, 9]), vec![2, 9, 9]);
    let plain = HidSummary {
        report_ids: false,
        max_output: 3,
        ..HidSummary::default()
    };
    assert_eq!(normalize_output(&plain, 0, &[7, 8, 9]), vec![0, 7, 8, 9]);
    assert_eq!(normalize_output(&plain, 0, &[0, 7, 8, 9]), vec![0, 7, 8, 9]);
}

fn bluetooth_summary() -> HidSummary {
    let mut descriptor = vec![0x05, 0x01, 0x09, 0x05, 0xA1, 0x01];
    descriptor.extend([0x85, 0x31, 0x75, 0x08, 0x95, 0x4D, 0x81, 0x02]);
    descriptor.extend([0x06, 0x00, 0xFF, 0x09, 0x22]);
    descriptor.extend([0x85, 0x31, 0x95, 0x4D, 0x91, 0x02]);
    descriptor.extend([0x85, 0x39, 0x96, 0x22, 0x02, 0x91, 0x02]);
    descriptor.push(0xC0);
    hid::parse(&descriptor).expect("descriptor")
}

#[test]
fn outputs_padded_by_windows_are_cut_to_their_report() {
    let summary = bluetooth_summary();
    let payload = |first: u8| {
        let mut data = vec![0u8; 77];
        data[0] = first;
        data[1] = 0x10;
        data
    };
    let with_id = |first: u8| {
        let mut data = vec![0x31];
        data.extend(payload(first));
        data
    };
    let mut padded = with_id(0x02);
    padded.resize(547, 0);
    assert_eq!(normalize_output(&summary, 0x31, &padded), with_id(0x02));
    assert_eq!(
        normalize_output(&summary, 0x31, &with_id(0x31)),
        with_id(0x31)
    );
    assert_eq!(
        normalize_output(&summary, 0x31, &payload(0x31)),
        with_id(0x31)
    );
    assert_eq!(
        normalize_output(&summary, 0x31, &payload(0x02)),
        with_id(0x02)
    );
    assert!(normalize_output(&summary, 0x31, &padded).len() <= hid::MAX_REPORT_BYTES);
}
