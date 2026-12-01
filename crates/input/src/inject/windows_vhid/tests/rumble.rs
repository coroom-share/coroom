use super::*;

#[test]
fn wired_xbox_pads_keep_their_identity_on_an_xbox_360() {
    let device = FakeDevice::with_xusb(1);
    let mut pads = VhidGamepads::with_keepalive(device.clone(), NO_KEEPALIVE).unwrap();
    pads.assign(1).unwrap();
    device.clear();
    let mut xbox = raw_device(GamepadTransport::XInput);
    xbox.vendor = 0x045E;
    xbox.product = 0x0B12;
    pads.connect_raw(1, &xbox).unwrap();
    assert_eq!(
        device.calls(),
        vec![
            Call::Deactivate(0),
            Call::Activate(0, 0x045E, 0x0B12),
            Call::State(0, XusbState::default()),
        ]
    );
    pads.inject(&button(1, GamepadButton::Y, true), ONE)
        .unwrap();
    let mut pressed = PadReport::neutral();
    pressed.set_button(GamepadButton::Y, true);
    assert_eq!(
        device.calls().last(),
        Some(&Call::State(0, pressed.to_xusb()))
    );

    let bare = FakeDevice::with_xusb(0);
    let mut pads = VhidGamepads::with_keepalive(bare.clone(), NO_KEEPALIVE).unwrap();
    pads.assign(1).unwrap();
    assert!(matches!(
        pads.connect_raw(1, &xbox),
        Err(InputError::Unsupported(text)) if text.contains("Xbox 360")
    ));
    assert_eq!(pads.targets()[&1], Target::Hid(0));
}

#[test]
fn xbox_360_vibration_reaches_its_slot_once_per_change() {
    let device = FakeDevice::with_xusb(2);
    let mut pads = VhidGamepads::with_keepalive(device.clone(), NO_KEEPALIVE).unwrap();
    pads.assign(2).unwrap();
    pads.assign(5).unwrap();
    pads.assign(7).unwrap();
    assert_eq!(
        pads.targets(),
        BTreeMap::from([
            (2, Target::Xusb(0)),
            (5, Target::Xusb(1)),
            (7, Target::Hid(6))
        ])
    );
    assert_eq!(pads.take_rumble(), vec![], "stopped when activated");

    device.set_rumble(1, 0x80, 0x40);
    assert_eq!(pads.take_rumble(), vec![(5, Rumble::new(0x8080, 0x4040))]);
    assert_eq!(pads.take_rumble(), vec![]);
    device.set_rumble(1, 0x80, 0x40);
    assert_eq!(pads.take_rumble(), vec![]);
    device.set_rumble(0, 0xFF, 0);
    device.set_rumble(1, 0, 0);
    assert_eq!(
        pads.take_rumble(),
        vec![(2, Rumble::new(0xFFFF, 0)), (5, Rumble::OFF)]
    );

    let mut xbox = raw_device(GamepadTransport::XInput);
    xbox.vendor = 0x045E;
    xbox.product = 0x0B12;
    pads.connect_raw(2, &xbox).unwrap();
    assert_eq!(pads.take_rumble(), vec![(2, Rumble::OFF)]);
    device.set_rumble(0, 0x10, 0x20);
    assert_eq!(pads.take_rumble(), vec![(2, Rumble::new(0x1010, 0x2020))]);
    pads.release(2).unwrap();
    assert_eq!(pads.take_rumble(), vec![(2, Rumble::OFF)]);
    assert_eq!(pads.take_rumble(), vec![]);
}

#[test]
fn the_rumble_answer_follows_the_header_structure() {
    let read = XusbRumble::parse(&[0x34, 0x12, 0xFF, 0xFF, 7, 0, 0, 1]).unwrap();
    assert_eq!(
        read,
        XusbRumble {
            left: 0x1234,
            right: 0xFFFF,
            sequence: 0x0100_0007,
        }
    );
    assert_eq!(read.rumble(), Rumble::new(0x1234, 0xFFFF));
    assert!(XusbRumble::parse(&[0; 7]).is_err());
    assert!(XusbRumble::parse(&[0; 9]).is_err());
}
