use super::*;

#[test]
fn the_declaration_is_repeated_until_the_host_answers() {
    use std::sync::atomic::Ordering;
    let (mut pads, link, _) = pads();
    link.unanswered.store(true, Ordering::Release);
    pads.device_added(7, key("Sample gamepad"));
    pads.set_slot(Some(2));
    let first = link.take_pads();
    assert_eq!(first.len(), 1);
    let deadline = Instant::now() + Duration::from_secs(20);
    let repeated = loop {
        pads.poll();
        let sent = link.take_pads();
        if !sent.is_empty() || Instant::now() >= deadline {
            break sent;
        }
        std::thread::yield_now();
    };
    assert_eq!(repeated, first, "the same declaration is repeated");

    link.unanswered.store(false, Ordering::Release);
    let quiet = Instant::now() + 2 * DECLARE_RETRY;
    while Instant::now() < quiet {
        pads.poll();
        std::thread::yield_now();
    }
    assert!(link.take_pads().is_empty(), "answered, it is not repeated");
}

#[test]
fn a_pad_is_announced_converted_when_it_gets_a_slot() {
    let (mut pads, link, _) = pads();
    pads.device_added(7, key("Sample gamepad"));
    assert!(link.take().is_empty());
    assert!(link.take_pads().is_empty());
    assert_eq!(
        pads.pads(),
        vec![ConnectedPad {
            key: key("Sample gamepad"),
            looks: PadLooks::Gamepad,
            kind: PadKind::Converted(CONVERTED_KIND),
            active: false,
        }]
    );
    pads.set_slot(Some(2));
    assert_eq!(
        link.take(),
        vec![InputEvent::GamepadConnected {
            slot: 2,
            kind: GamepadKind::Xbox
        }]
    );
    assert_eq!(
        link.take_pads(),
        vec![PadData::Device {
            slot: 2,
            device: GamepadDevice {
                name: "Sample gamepad".to_owned(),
                vendor: 0x1234,
                product: 0x5678,
                version: 0,
                bus: 3,
                transport: GamepadTransport::Converted {
                    reason: CONVERTED_REASON.to_owned()
                },
            },
        }]
    );
    assert!(pads.pads()[0].active);
    assert_eq!(pads.active(), Some((2, 7)));
    pads.set_slot(Some(2));
    pads.device_added(7, key("Sample gamepad"));
    assert!(link.take().is_empty());
    pads.set_slot(Some(3));
    assert_eq!(
        link.take(),
        vec![
            InputEvent::GamepadDisconnected { slot: 2 },
            InputEvent::GamepadConnected {
                slot: 3,
                kind: GamepadKind::Xbox
            }
        ]
    );
    pads.set_slot(None);
    assert_eq!(
        link.take(),
        vec![InputEvent::GamepadDisconnected { slot: 3 }]
    );
    assert_eq!(pads.active(), None);
}

#[test]
fn buttons_go_once_per_change_with_their_time() {
    let (mut pads, link, _) = connected();
    let at = Instant::now();
    assert!(pads.on_key(7, keycode::KEYCODE_BUTTON_A, true, at));
    assert!(pads.on_key(7, keycode::KEYCODE_BUTTON_A, true, at));
    assert!(pads.on_key(7, keycode::KEYCODE_BACK, true, at));
    assert!(pads.on_key(7, keycode::KEYCODE_BUTTON_A, false, at));
    let events = std::mem::take(&mut *link.events.lock().unwrap());
    assert_eq!(
        events,
        vec![
            (pressed(2, GamepadButton::A, true), Some(at)),
            (pressed(2, GamepadButton::Back, true), Some(at)),
            (pressed(2, GamepadButton::A, false), Some(at)),
        ]
    );
    assert!(!pads.on_key(7, 29, true, at));
    assert!(!pads.on_key(99, keycode::KEYCODE_BUTTON_A, true, at));
    assert!(!pads.on_motion(99, &PadAxes::default(), at));
    assert!(link.take().is_empty());
}
