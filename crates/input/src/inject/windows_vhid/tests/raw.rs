use super::*;

#[test]
fn raw_hid_pads_replace_the_converted_one_and_come_back() {
    let device = FakeDevice::with_xusb(1);
    let mut pads = VhidGamepads::with_keepalive(device.clone(), NO_KEEPALIVE).unwrap();
    pads.assign(2).unwrap();
    device.clear();

    let hid = raw_device(GamepadTransport::Hid {
        descriptor: RAW_DESCRIPTOR.to_vec(),
        features: vec![(2, vec![2, 7, 7])],
    });
    pads.connect_raw(2, &hid).unwrap();
    assert_eq!(
        device.calls(),
        vec![
            Call::Deactivate(0),
            Call::Create(
                1,
                PadSpec {
                    vendor: 0x2DC8,
                    product: 0x6012,
                    version: 0x0114,
                    descriptor: RAW_DESCRIPTOR.to_vec(),
                    neutral: Vec::new(),
                    features: vec![vec![2, 7, 7]],
                }
            ),
        ],
        "the Xbox 360 is released and the guest gamepad takes the HID of its slot"
    );
    assert_eq!(pads.targets()[&2], Target::Hid(1));

    device.clear();
    pads.raw_report(2, &[1, 0x81]).unwrap();
    pads.inject(&button(2, GamepadButton::A, true), ONE)
        .unwrap();
    assert_eq!(device.calls(), vec![Call::Input(1, vec![1, 0x81])]);
    assert_eq!(pads.raw_report(3, &[1, 0]), Err(InputError::NoSuchSlot(3)));

    device.outputs.lock().unwrap().extend([
        DriverOutput {
            pad: 1,
            kind: OUTPUT_REPORT,
            report_id: 5,
            data: vec![0x40, 0x40, 0],
        },
        DriverOutput {
            pad: 1,
            kind: OUTPUT_FEATURE,
            report_id: 2,
            data: vec![2, 1],
        },
        DriverOutput {
            pad: 6,
            kind: OUTPUT_REPORT,
            report_id: 5,
            data: vec![5, 1, 1, 1],
        },
    ]);
    assert_eq!(pads.take_outputs(), vec![(2, vec![5, 0x40, 0x40, 0])]);
    assert!(pads.take_outputs().is_empty());

    device.clear();
    pads.disconnect_raw(2).unwrap();
    assert_eq!(
        device.calls(),
        vec![
            Call::Destroy(1),
            Call::Activate(0, XBOX360_VENDOR, XBOX360_PRODUCT),
            Call::State(0, XusbState::default()),
        ]
    );
    pads.disconnect_raw(2).unwrap();
    assert_eq!(device.calls().len(), 3, "it was already converted");

    *device.reject_create.lock().unwrap() = true;
    device.clear();
    assert!(pads.connect_raw(2, &hid).is_err());
    assert_eq!(pads.targets()[&2], Target::Xusb(0));
    assert_eq!(
        device.calls(),
        vec![
            Call::Deactivate(0),
            Call::Activate(0, XBOX360_VENDOR, XBOX360_PRODUCT),
            Call::State(0, XusbState::default()),
        ]
    );
    let broken = raw_device(GamepadTransport::Hid {
        descriptor: vec![0xA1, 0x01],
        features: Vec::new(),
    });
    assert!(pads.connect_raw(2, &broken).is_err());
    assert!(
        pads.connect_raw(
            2,
            &raw_device(GamepadTransport::Converted {
                reason: "no hidraw".to_owned()
            })
        )
        .is_err()
    );
    assert_eq!(pads.connect_raw(6, &hid), Err(InputError::NoSuchSlot(6)));
}
