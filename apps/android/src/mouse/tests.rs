use super::*;

#[test]
fn slow_motion_adds_up_instead_of_being_lost() {
    let mut mouse = Mouse::default();
    assert_eq!(mouse.motion(0.4, -0.4), None);
    assert_eq!(mouse.motion(0.4, -0.4), None);
    assert_eq!(
        mouse.motion(0.4, -0.4),
        Some(InputEvent::MouseMove { dx: 1, dy: -1 })
    );
    assert_eq!(
        mouse.motion(2.5, 3.0),
        Some(InputEvent::MouseMove { dx: 2, dy: 2 })
    );
    assert_eq!(
        mouse.motion(0.5, 0.0),
        Some(InputEvent::MouseMove { dx: 1, dy: 0 })
    );
    assert_eq!(mouse.motion(f32::NAN, f32::INFINITY), None);
}

#[test]
fn android_buttons_map_to_mouse_buttons_once() {
    assert_eq!(button_from_android(BUTTON_PRIMARY), Some(MouseButton::Left));
    assert_eq!(
        button_from_android(BUTTON_SECONDARY),
        Some(MouseButton::Right)
    );
    assert_eq!(
        button_from_android(BUTTON_TERTIARY),
        Some(MouseButton::Middle)
    );
    assert_eq!(button_from_android(BUTTON_BACK), Some(MouseButton::Back));
    assert_eq!(
        button_from_android(BUTTON_FORWARD),
        Some(MouseButton::Forward)
    );
    assert_eq!(button_from_android(32), None);

    let mut mouse = Mouse::default();
    let press = InputEvent::MouseButton {
        button: MouseButton::Left,
        pressed: true,
    };
    assert_eq!(mouse.button(BUTTON_PRIMARY, true), (true, Some(press)));
    assert_eq!(
        mouse.button(BUTTON_PRIMARY, true),
        (true, None),
        "already pressed"
    );
    assert_eq!(
        mouse.button(BUTTON_PRIMARY, false),
        (
            true,
            Some(InputEvent::MouseButton {
                button: MouseButton::Left,
                pressed: false,
            })
        )
    );
    assert_eq!(mouse.button(BUTTON_PRIMARY, false), (true, None));
    assert_eq!(mouse.button(64, true), (false, None));
}

#[test]
fn the_wheel_goes_in_120ths_of_a_notch_up_and_right_positive() {
    let mut mouse = Mouse::default();
    assert_eq!(
        mouse.wheel(0.0, 1.0),
        Some(InputEvent::Wheel { dx: 0, dy: 120 })
    );
    assert_eq!(
        mouse.wheel(-1.0, -2.0),
        Some(InputEvent::Wheel { dx: -120, dy: -240 })
    );
    assert_eq!(mouse.wheel(0.0, 0.004), None);
    assert_eq!(
        mouse.wheel(0.0, 0.006),
        Some(InputEvent::Wheel { dx: 0, dy: 1 })
    );
}

#[test]
fn releasing_lets_go_of_every_pressed_button_and_forgets_the_rest() {
    let mut mouse = Mouse::default();
    let _ = mouse.button(BUTTON_PRIMARY, true);
    let _ = mouse.button(BUTTON_BACK, true);
    let _ = mouse.motion(0.9, 0.0);
    let _ = mouse.wheel(0.0, 0.005);
    let released = mouse.release();
    assert_eq!(
        released,
        vec![
            InputEvent::MouseButton {
                button: MouseButton::Left,
                pressed: false,
            },
            InputEvent::MouseButton {
                button: MouseButton::Back,
                pressed: false,
            },
        ]
    );
    assert!(mouse.release().is_empty(), "nothing to release twice");
    assert_eq!(mouse.motion(0.2, 0.0), None, "the remainder was forgotten");
    assert_eq!(mouse.wheel(0.0, 0.005), None);
}

#[test]
fn text_is_sent_one_character_at_a_time_without_control_characters() {
    let events: Vec<_> = text_events("\u{f1}\u{e1}\n\u{1f600}\t\u{8}b").collect();
    assert_eq!(
        events,
        vec![
            InputEvent::Text { ch: '\u{f1}' },
            InputEvent::Text { ch: '\u{e1}' },
            InputEvent::Text { ch: '😀' },
            InputEvent::Text { ch: 'b' },
        ]
    );
    assert_eq!(text_events("").count(), 0);
}
