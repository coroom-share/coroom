use super::*;

#[test]
fn converted_pads_are_xbox_360_while_there_are_free_ones() {
    let device = FakeDevice::with_xusb(2);
    let mut pads = VhidGamepads::with_keepalive(device.clone(), NO_KEEPALIVE).unwrap();
    let rest = XusbState::default();

    pads.assign(2).unwrap();
    pads.assign(2).unwrap();
    assert_eq!(pads.assign(0), Err(InputError::NoSuchSlot(0)));
    assert_eq!(pads.assign(9), Err(InputError::NoSuchSlot(9)));
    pads.assign(5).unwrap();
    pads.assign(7).unwrap();
    assert_eq!(
        device.calls(),
        vec![
            Call::Activate(0, XBOX360_VENDOR, XBOX360_PRODUCT),
            Call::State(0, rest),
            Call::Activate(1, XBOX360_VENDOR, XBOX360_PRODUCT),
            Call::State(1, rest),
            Call::Create(6, PadSpec::generic()),
            generic_neutral(6),
        ],
        "two Xbox 360 and, with no more free, the generic one with the slot number"
    );
    assert_eq!(
        pads.targets(),
        BTreeMap::from([
            (2, Target::Xusb(0)),
            (5, Target::Xusb(1)),
            (7, Target::Hid(6))
        ])
    );

    device.clear();
    pads.inject(&button(2, GamepadButton::A, true), ONE)
        .unwrap();
    pads.inject(&button(7, GamepadButton::A, true), ONE)
        .unwrap();
    let mut pressed = PadReport::neutral();
    pressed.set_button(GamepadButton::A, true);
    assert_eq!(
        device.calls(),
        vec![
            Call::State(0, pressed.to_xusb()),
            Call::Input(6, pressed.to_bytes().to_vec())
        ]
    );
    assert_eq!(
        pads.inject(&button(3, GamepadButton::A, true), ONE),
        Err(InputError::NoSuchSlot(3))
    );
    pads.inject(&InputEvent::MouseMove { dx: 1, dy: 1 }, ONE)
        .unwrap();
    assert_eq!(device.calls().len(), 2, "the mouse sends nothing");

    let start = Instant::now();
    for value in 1..=50 {
        pads.inject(&axis(2, GamepadAxis::LeftX, value * 100), ONE)
            .unwrap();
    }
    pressed.set_axis(GamepadAxis::LeftX, 5000);
    let last = Call::State(0, pressed.to_xusb());
    assert!(device.wait_for(|calls| calls.last() == Some(&last)));
    let reports = device.calls().len() - 2;
    let allowed = start.elapsed().as_millis() / REPORT_INTERVAL.as_millis() + 2;
    assert!(
        reports as u128 <= allowed,
        "{reports} reports in {:?}",
        start.elapsed()
    );

    pads.inject(&InputEvent::GamepadDisconnected { slot: 2 }, ONE)
        .unwrap();
    assert_eq!(device.calls().last(), Some(&Call::State(0, rest)));
    pads.release(2).unwrap();
    assert_eq!(device.calls().last(), Some(&Call::Deactivate(0)));
    assert_eq!(pads.release(2), Err(InputError::NoSuchSlot(2)));
    pads.release(7).unwrap();
    assert_eq!(device.calls().last(), Some(&Call::Destroy(6)));
    pads.assign(8).unwrap();
    assert_eq!(pads.targets()[&8], Target::Xusb(0));

    let bare = FakeDevice::with_xusb(0);
    let mut pads = VhidGamepads::with_keepalive(bare.clone(), NO_KEEPALIVE).unwrap();
    pads.assign(1).unwrap();
    assert_eq!(
        bare.calls(),
        vec![Call::Create(0, PadSpec::generic()), generic_neutral(0)]
    );
}

#[test]
fn release_guest_rests_only_that_guests_pads() {
    let device = FakeDevice::with_xusb(4);
    let mut pads = VhidGamepads::with_keepalive(device.clone(), NO_KEEPALIVE).unwrap();
    pads.assign(1).unwrap();
    pads.assign(4).unwrap();
    pads.inject(&button(1, GamepadButton::B, true), ONE)
        .unwrap();
    pads.inject(&button(4, GamepadButton::X, true), TWO)
        .unwrap();
    let before = device.calls().len();
    pads.release_guest(ONE).unwrap();
    assert_eq!(
        device.calls()[before..],
        [Call::State(0, XusbState::default())],
        "only slot 1 (the first Xbox 360) returns to rest"
    );
}

#[test]
fn idle_gamepads_repeat_their_state_for_the_watchdog() {
    let device = FakeDevice::with_xusb(1);
    let mut pads = VhidGamepads::with_keepalive(device.clone(), Duration::from_millis(5)).unwrap();
    pads.assign(3).unwrap();
    let repeated = |calls: &[Call]| {
        calls
            .iter()
            .filter(|call| **call == Call::State(0, XusbState::default()))
            .count()
    };
    assert!(
        device.wait_for(|calls| repeated(calls) >= 4),
        "{:?}",
        device.calls()
    );

    pads.release(3).unwrap();
    let after = device.calls().len();
    std::thread::sleep(Duration::from_millis(30));
    assert_eq!(device.calls().len(), after);
    assert_eq!(device.calls().last(), Some(&Call::Deactivate(0)));
}
