use coroom_proto::input::*;
use proptest::prelude::*;

fn slot() -> impl Strategy<Value = u8> {
    1..=MAX_GAMEPAD_SLOTS
}

pub fn event() -> impl Strategy<Value = InputEvent> {
    prop_oneof![
        (any::<u16>(), any::<bool>()).prop_map(|(code, pressed)| InputEvent::Key { code, pressed }),
        (
            prop::sample::select(MouseButton::ALL.to_vec()),
            any::<bool>()
        )
            .prop_map(|(button, pressed)| InputEvent::MouseButton { button, pressed }),
        (any::<i32>(), any::<i32>()).prop_map(|(dx, dy)| InputEvent::MouseMove { dx, dy }),
        (any::<u16>(), any::<u16>()).prop_map(|(x, y)| InputEvent::MouseMoveAbsolute { x, y }),
        (any::<i32>(), any::<i32>()).prop_map(|(dx, dy)| InputEvent::Wheel { dx, dy }),
        slot().prop_map(|slot| InputEvent::GamepadConnected {
            slot,
            kind: GamepadKind::Xbox
        }),
        slot().prop_map(|slot| InputEvent::GamepadDisconnected { slot }),
        (
            slot(),
            prop::sample::select(GamepadButton::ALL.to_vec()),
            any::<bool>()
        )
            .prop_map(|(slot, button, pressed)| InputEvent::GamepadButton {
                slot,
                button,
                pressed
            }),
        (
            slot(),
            prop::sample::select(GamepadAxis::ALL.to_vec()),
            any::<i16>()
        )
            .prop_map(|(slot, axis, value)| InputEvent::GamepadAxis { slot, axis, value }),
        Just(InputEvent::ReleaseAll),
        any::<char>().prop_map(|ch| InputEvent::Text { ch }),
    ]
}

pub fn events() -> impl Strategy<Value = Vec<InputEvent>> {
    prop::collection::vec(event(), 0..=MAX_EVENTS)
}

fn pad() -> impl Strategy<Value = PadData> {
    let bytes = |max: usize| prop::collection::vec(any::<u8>(), 1..max);
    let transport = prop_oneof![
        (
            bytes(300),
            prop::collection::vec((any::<u8>(), bytes(80)), 0..4)
        )
            .prop_map(|(descriptor, features)| GamepadTransport::Hid {
                descriptor,
                features
            }),
        Just(GamepadTransport::XInput),
        "[a-z ]{0,40}".prop_map(|reason| GamepadTransport::Converted { reason }),
    ];
    prop_oneof![
        (slot(), bytes(80)).prop_map(|(slot, data)| PadData::Report { slot, data }),
        (slot(), "[A-Za-z0-9 ]{0,60}", any::<[u16; 4]>(), transport).prop_map(
            |(slot, name, [vendor, product, version, bus], transport)| PadData::Device {
                slot,
                device: GamepadDevice {
                    name,
                    vendor,
                    product,
                    version,
                    bus,
                    transport,
                },
            }
        ),
    ]
}

pub fn pads() -> impl Strategy<Value = Vec<PadData>> {
    prop::collection::vec(pad(), 0..4)
}

pub fn state() -> impl Strategy<Value = InputState> {
    events().prop_map(|events| {
        let mut state = InputState::default();
        for event in &events {
            state.apply(event);
        }
        state
    })
}
