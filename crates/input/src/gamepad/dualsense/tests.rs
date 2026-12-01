use super::*;

const BUS_USB: u16 = 3;

const USB_REST: [u8; 16] = [
    0x01, 0x80, 0x80, 0x80, 0x80, 0x00, 0x00, 0x2a, 0x08, 0x00, 0x00, 0x00, 0x11, 0x22, 0x33, 0x44,
];

const USB_CROSS_AND_LEFT: [u8; 16] = [
    0x01, 0x00, 0x80, 0x80, 0xff, 0xff, 0x40, 0x2b, 0x26, 0x05, 0x01, 0x00, 0x11, 0x22, 0x33, 0x44,
];

const BLUETOOTH_SHORT_CIRCLE: [u8; 10] =
    [0x01, 0x80, 0x00, 0xff, 0x80, 0x44, 0x22, 0x02, 0x00, 0xff];

const BLUETOOTH_FULL_TRIANGLE: [u8; 14] = [
    0x31, 0x51, 0x80, 0x80, 0x80, 0x80, 0x00, 0x00, 0x07, 0x88, 0xc0, 0x00, 0x00, 0x00,
];

fn events(before: &PadState, after: &PadState) -> Vec<InputEvent> {
    let mut out = Vec::new();
    before.changes(1, after, |event| out.push(event));
    out
}

#[test]
fn the_family_is_recognised_by_its_ids() {
    assert!(is_dualsense(0x054c, 0x0ce6));
    assert!(is_dualsense(0x054c, 0x0df2));
    assert!(!is_dualsense(0x054c, 0x09cc));
    assert!(!is_dualsense(0x1234, 0x0ce6));
}

#[test]
fn a_usb_report_at_rest_decodes_to_nothing_held() {
    assert_eq!(
        PadState::decode(BUS_USB, &USB_REST),
        Some(PadState::default())
    );
}

#[test]
fn a_usb_report_gives_buttons_hat_sticks_and_triggers() {
    let state = PadState::decode(BUS_USB, &USB_CROSS_AND_LEFT).expect("decodes");
    for button in [
        GamepadButton::A,
        GamepadButton::DPadLeft,
        GamepadButton::LeftBumper,
        GamepadButton::Guide,
    ] {
        assert!(state.pressed(button), "{button:?}");
    }
    assert!(!state.pressed(GamepadButton::B));
    assert!(!state.pressed(GamepadButton::DPadUp));
    assert_eq!(state.axis(GamepadAxis::LeftX), -i16::MAX);
    assert_eq!(state.axis(GamepadAxis::LeftY), 0);
    assert_eq!(state.axis(GamepadAxis::RightY), -i16::MAX);
    assert_eq!(state.axis(GamepadAxis::LeftTrigger), i16::MAX);
    assert!((8_000..8_500).contains(&state.axis(GamepadAxis::RightTrigger)));
}

#[test]
fn the_short_bluetooth_report_has_the_triggers_after_the_buttons() {
    let state = PadState::decode(BUS_BLUETOOTH, &BLUETOOTH_SHORT_CIRCLE).expect("decodes");
    assert!(state.pressed(GamepadButton::B));
    assert!(state.pressed(GamepadButton::DPadDown));
    assert!(state.pressed(GamepadButton::RightBumper));
    assert!(state.pressed(GamepadButton::Start));
    assert!(!state.pressed(GamepadButton::Guide));
    assert_eq!(state.axis(GamepadAxis::LeftY), i16::MAX);
    assert_eq!(state.axis(GamepadAxis::RightX), i16::MAX);
    assert_eq!(state.axis(GamepadAxis::LeftTrigger), 0);
    assert_eq!(state.axis(GamepadAxis::RightTrigger), i16::MAX);
}

#[test]
fn the_full_bluetooth_report_is_the_usb_layout_one_byte_later() {
    let state = PadState::decode(BUS_BLUETOOTH, &BLUETOOTH_FULL_TRIANGLE).expect("decodes");
    assert!(state.pressed(GamepadButton::Y));
    assert!(state.pressed(GamepadButton::LeftStick));
    assert!(state.pressed(GamepadButton::RightStick));
    assert_eq!(state.axes, [0; 6]);
}

#[test]
fn unknown_or_short_reports_are_not_decoded() {
    assert_eq!(PadState::decode(BUS_USB, &[]), None);
    assert_eq!(PadState::decode(BUS_USB, &USB_REST[..8]), None);
    assert_eq!(PadState::decode(BUS_USB, &BLUETOOTH_FULL_TRIANGLE), None);
    assert_eq!(PadState::decode(BUS_BLUETOOTH, &[0x02; 20]), None);
    let mut bad_hat = USB_REST;
    bad_hat[8] = 0x0f;
    assert_eq!(PadState::decode(BUS_USB, &bad_hat), None);
}

#[test]
fn only_what_changed_becomes_events() {
    let rest = PadState::default();
    let held = PadState::decode(BUS_USB, &USB_CROSS_AND_LEFT).expect("decodes");
    let pressed = events(&rest, &held);
    assert!(pressed.contains(&InputEvent::GamepadButton {
        slot: 1,
        button: GamepadButton::A,
        pressed: true
    }));
    assert!(pressed.contains(&InputEvent::GamepadAxis {
        slot: 1,
        axis: GamepadAxis::LeftX,
        value: -i16::MAX
    }));
    assert_eq!(pressed.len(), 8);
    assert!(events(&held, &held).is_empty());
    let released = events(&held, &rest);
    assert_eq!(released.len(), 8);
    assert!(released.contains(&InputEvent::GamepadButton {
        slot: 1,
        button: GamepadButton::Guide,
        pressed: false
    }));
}
