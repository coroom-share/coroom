use super::*;

#[test]
fn sticks_have_the_gilrs_values_and_y_points_up() {
    let (mut pads, link, _) = connected();
    let at = Instant::now();
    let mut axes = PadAxes {
        x: 1.0,
        y: -1.0,
        z: -0.5,
        rz: 0.5,
        ..PadAxes::default()
    };
    assert!(pads.on_motion(7, &axes, at));
    assert_eq!(
        link.take(),
        vec![
            axis(2, GamepadAxis::LeftX, i16::MAX),
            axis(2, GamepadAxis::LeftY, i16::MAX),
            axis(2, GamepadAxis::RightX, stick_value(-0.5)),
            axis(2, GamepadAxis::RightY, stick_value(-0.5)),
        ]
    );
    axes.x = 0.999;
    pads.on_motion(7, &axes, at);
    assert!(link.take().is_empty());
    axes.x = 0.01;
    pads.on_motion(7, &axes, at);
    assert_eq!(link.take(), vec![axis(2, GamepadAxis::LeftX, 0)]);
    axes.y = f32::NAN;
    pads.on_motion(7, &axes, at);
    assert_eq!(link.take(), vec![axis(2, GamepadAxis::LeftY, 0)]);
}

#[test]
fn triggers_on_both_axes_go_once() {
    let (mut pads, link, _) = connected();
    let at = Instant::now();
    let both = PadAxes {
        ltrigger: 0.5,
        brake: 0.5,
        rtrigger: 1.0,
        gas: 1.0,
        ..PadAxes::default()
    };
    pads.on_motion(7, &both, at);
    assert_eq!(
        link.take(),
        vec![
            axis(2, GamepadAxis::LeftTrigger, trigger_value(0.5)),
            axis(2, GamepadAxis::RightTrigger, i16::MAX),
        ]
    );
    pads.on_motion(7, &both, at);
    assert!(link.take().is_empty());
    let only_brake = PadAxes {
        brake: 0.25,
        ..PadAxes::default()
    };
    pads.on_motion(7, &only_brake, at);
    assert_eq!(
        link.take(),
        vec![
            axis(2, GamepadAxis::LeftTrigger, trigger_value(0.25)),
            axis(2, GamepadAxis::RightTrigger, 0),
        ]
    );
    assert!(pads.on_key(7, keycode::KEYCODE_BUTTON_L2, true, at));
    assert!(link.take().is_empty());
}

#[test]
fn digital_triggers_are_full_axes() {
    let (mut pads, link, _) = connected();
    let at = Instant::now();
    assert!(pads.on_key(7, keycode::KEYCODE_BUTTON_R2, true, at));
    assert_eq!(
        link.take(),
        vec![axis(2, GamepadAxis::RightTrigger, i16::MAX)]
    );
    pads.on_motion(7, &PadAxes::default(), at);
    assert!(link.take().is_empty());
    assert!(pads.on_key(7, keycode::KEYCODE_BUTTON_R2, false, at));
    assert_eq!(link.take(), vec![axis(2, GamepadAxis::RightTrigger, 0)]);
}

#[test]
fn the_dpad_as_keys_or_hat_goes_once() {
    let (mut pads, link, _) = connected();
    let at = Instant::now();
    let right = PadAxes {
        hat_x: 1.0,
        ..PadAxes::default()
    };
    pads.on_motion(7, &right, at);
    pads.on_motion(7, &right, at);
    pads.on_motion(7, &PadAxes::default(), at);
    assert_eq!(
        link.take(),
        vec![
            pressed(2, GamepadButton::DPadRight, true),
            pressed(2, GamepadButton::DPadRight, false),
        ]
    );
    assert!(pads.on_key(7, keycode::KEYCODE_DPAD_LEFT, true, at));
    assert!(pads.on_key(7, keycode::KEYCODE_DPAD_LEFT, false, at));
    assert_eq!(
        link.take(),
        vec![
            pressed(2, GamepadButton::DPadLeft, true),
            pressed(2, GamepadButton::DPadLeft, false),
        ]
    );
    let up = PadAxes {
        hat_y: -1.0,
        ..PadAxes::default()
    };
    pads.on_motion(7, &up, at);
    pads.on_key(7, keycode::KEYCODE_DPAD_UP, true, at);
    pads.on_key(7, keycode::KEYCODE_DPAD_UP, false, at);
    assert_eq!(link.take(), vec![pressed(2, GamepadButton::DPadUp, true)]);
    pads.on_motion(7, &PadAxes::default(), at);
    assert_eq!(link.take(), vec![pressed(2, GamepadButton::DPadUp, false)]);
    pads.on_motion(
        7,
        &PadAxes {
            hat_y: 1.0,
            ..PadAxes::default()
        },
        at,
    );
    assert_eq!(link.take(), vec![pressed(2, GamepadButton::DPadDown, true)]);
}
