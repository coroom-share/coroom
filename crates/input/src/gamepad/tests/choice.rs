use super::*;

#[test]
fn auto_never_sends_what_does_not_look_like_a_pad() {
    let key = |name: &str| PadKey {
        vendor: 0x1234,
        product: 0x5678,
        name: name.to_owned(),
    };
    let (pad, wheel, keyboard) = (
        key("Sample gamepad"),
        key("Sample wheel"),
        key("Sample keyboard"),
    );
    let auto = |list: &[(&PadKey, PadLooks)]| pick_index(&PadChoice::Auto, list.iter().copied());
    assert_eq!(
        auto(&[
            (&pad, PadLooks::Gamepad),
            (&wheel, PadLooks::Joystick),
            (&keyboard, PadLooks::NotAPad),
        ]),
        Some(0)
    );
    assert_eq!(
        auto(&[(&wheel, PadLooks::Joystick), (&keyboard, PadLooks::NotAPad)]),
        Some(0)
    );
    assert_eq!(auto(&[(&keyboard, PadLooks::NotAPad)]), None);
    assert_eq!(
        auto(&[
            (&pad, PadLooks::Gamepad),
            (&pad, PadLooks::Gamepad),
            (&wheel, PadLooks::Joystick),
        ]),
        Some(1)
    );
    let chosen = PadChoice::Pad(keyboard.clone());
    assert_eq!(
        pick_index(
            &chosen,
            [(&pad, PadLooks::Gamepad), (&keyboard, PadLooks::NotAPad)].into_iter()
        ),
        Some(1)
    );
}

#[test]
fn auto_asks_when_there_is_doubt_and_keeps_the_pad_that_goes() {
    let key = |name: &str| PadKey {
        vendor: 0x1234,
        product: 0x5678,
        name: name.to_owned(),
    };
    let (one, two, wheel, keyboard) = (
        key("Sample gamepad"),
        key("Sample gamepad 2"),
        key("Sample wheel"),
        key("Sample keyboard"),
    );
    let auto = |list: &[(&PadKey, PadLooks)], current| {
        pick_or_ask(&PadChoice::Auto, list.iter().copied(), current)
    };
    assert_eq!(auto(&[], None), None);
    assert_eq!(
        auto(
            &[(&keyboard, PadLooks::NotAPad), (&one, PadLooks::Gamepad)],
            None
        ),
        Some(1)
    );
    let both = [(&one, PadLooks::Gamepad), (&two, PadLooks::Gamepad)];
    assert_eq!(auto(&both, None), None);
    assert_eq!(auto(&[(&wheel, PadLooks::Joystick)], None), None);
    assert_eq!(auto(&[(&keyboard, PadLooks::NotAPad)], None), None);
    assert_eq!(auto(&both, Some(0)), Some(0));
    let chosen = PadChoice::Pad(keyboard.clone());
    assert_eq!(
        pick_or_ask(
            &chosen,
            [(&one, PadLooks::Gamepad), (&keyboard, PadLooks::NotAPad)].into_iter(),
            Some(0)
        ),
        Some(1)
    );
}

#[test]
fn devices_are_classified_by_the_buttons_they_declare() {
    assert_eq!(
        PadLooks::from_codes(0x130..=0x13e, false),
        PadLooks::Gamepad
    );
    assert_eq!(PadLooks::from_codes(0x120..=0x12b, true), PadLooks::Gamepad);
    assert_eq!(
        PadLooks::from_codes(0x120..=0x12b, false),
        PadLooks::Joystick
    );
    assert_eq!(
        PadLooks::from_codes([0x150, 0x151], false),
        PadLooks::Joystick
    );
    let keyboard = (1..=83).chain([0x120, 0x121]);
    assert_eq!(PadLooks::from_codes(keyboard, false), PadLooks::NotAPad);
    assert_eq!(
        PadLooks::from_codes((1..=83).chain([0x130]), false),
        PadLooks::NotAPad
    );
    assert_eq!(
        PadLooks::from_codes([0x110, 0x111, 0x120], false),
        PadLooks::NotAPad
    );
    assert_eq!(
        PadLooks::from_codes([113, 114, 115, 164], false),
        PadLooks::NotAPad
    );
    assert_eq!(PadLooks::from_codes([], false), PadLooks::NotAPad);
}
