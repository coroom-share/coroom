use super::*;

#[test]
fn audio_shortcuts_and_push_to_talk_stay_local() {
    let mut capture = allowed();
    let key = |capture: &mut InputCapture, code: KeyCode, pressed: bool| {
        capture.key(PhysicalKey::Code(code), pressed, false)
    };
    key(&mut capture, KeyCode::ControlLeft, true);
    key(&mut capture, KeyCode::AltLeft, true);
    assert_eq!(
        key(&mut capture, KeyCode::KeyM, true),
        vec![Action::ToggleMicMute]
    );
    assert_eq!(
        key(&mut capture, KeyCode::KeyV, true),
        vec![Action::ToggleGameMute]
    );
    assert_eq!(
        key(&mut capture, KeyCode::KeyI, true),
        vec![Action::ToggleVideo],
        "the video turns off on the guest: it does not reach the host"
    );
    key(&mut capture, KeyCode::AltLeft, false);
    key(&mut capture, KeyCode::ControlLeft, false);
    capture.set_push_to_talk(Some(KeyCode::F12));
    assert_eq!(
        key(&mut capture, KeyCode::F12, true),
        vec![Action::PushToTalk(true)]
    );
    assert!(
        capture
            .key(PhysicalKey::Code(KeyCode::F12), true, true)
            .is_empty(),
        "the repeat does not count"
    );
    assert_eq!(
        key(&mut capture, KeyCode::F12, false),
        vec![Action::PushToTalk(false)]
    );
    key(&mut capture, KeyCode::F12, true);
    let lost = capture.on_window_event(&WindowEvent::Focused(false));
    assert!(lost.contains(&Action::PushToTalk(false)), "{lost:?}");
    capture.on_window_event(&WindowEvent::Focused(true));
    capture.on_window_event(&click(true));
    capture.set_push_to_talk(None);
    assert!(!sent(&key(&mut capture, KeyCode::F12, true)).is_empty());
}

#[test]
fn the_toggle_shortcut_switches_to_immersive_and_back() {
    let mut capture = allowed();
    let key = |capture: &mut InputCapture, code: KeyCode, pressed: bool| {
        capture.key(PhysicalKey::Code(code), pressed, false)
    };
    assert_eq!(
        sent(&key(&mut capture, KeyCode::ControlLeft, true)),
        vec![InputEvent::Key {
            code: 29,
            pressed: true
        }]
    );
    key(&mut capture, KeyCode::AltLeft, true);
    let actions = key(&mut capture, KeyCode::KeyG, true);
    assert_eq!(
        actions,
        vec![Action::Send(InputEvent::ReleaseAll), Action::Grab(true)]
    );
    assert_eq!(capture.mode(), CaptureMode::Immersive);
    assert!(
        key(&mut capture, KeyCode::KeyG, false).is_empty(),
        "G is not sent"
    );
    assert_eq!(
        sent(&capture.on_mouse_motion(2.6, -1.2)),
        vec![InputEvent::MouseMove { dx: 2, dy: -1 }]
    );
    assert_eq!(
        sent(&capture.on_mouse_motion(0.6, -0.9)),
        vec![InputEvent::MouseMove { dx: 1, dy: -1 }],
        "the remainders accumulate"
    );
    assert_eq!(
        key(&mut capture, KeyCode::KeyS, true),
        vec![Action::ToggleOverlay]
    );
    let back = key(&mut capture, KeyCode::KeyG, true);
    assert!(back.contains(&Action::Grab(false)));
    assert_eq!(capture.mode(), CaptureMode::Desktop);
}

#[test]
fn the_system_modifiers_reseed_the_shortcut_state_without_sending() {
    let mut capture = allowed();
    capture.set_modifiers(true, true);
    assert_eq!(
        capture.key(PhysicalKey::Code(KeyCode::KeyS), true, false),
        vec![Action::ToggleOverlay]
    );
    capture.set_modifiers(false, false);
    assert_eq!(
        sent(&capture.key(PhysicalKey::Code(KeyCode::KeyS), true, false)),
        vec![InputEvent::Key {
            code: 31,
            pressed: true
        }]
    );
}

#[test]
fn losing_focus_releases_everything() {
    let mut capture = allowed();
    capture.key(PhysicalKey::Code(KeyCode::KeyW), true, false);
    assert!(
        capture
            .key(PhysicalKey::Code(KeyCode::KeyW), true, true)
            .is_empty(),
        "repeat"
    );
    capture.on_window_event(&click(true));
    let actions = capture.on_window_event(&WindowEvent::Focused(false));
    assert_eq!(actions, vec![Action::Send(InputEvent::ReleaseAll)]);
    assert!(
        capture
            .key(PhysicalKey::Code(KeyCode::KeyW), false, false)
            .is_empty()
    );
}

#[test]
fn an_immersive_click_regrabs_without_reaching_the_game() {
    let mut capture = allowed();
    capture.key(PhysicalKey::Code(KeyCode::ControlRight), true, false);
    capture.key(PhysicalKey::Code(KeyCode::AltRight), true, false);
    capture.set_modifiers(true, true);
    capture.key(PhysicalKey::Code(KeyCode::KeyG), true, false);
    capture.on_window_event(&WindowEvent::Focused(false));
    assert!(!capture.grabbed());
    capture.on_window_event(&WindowEvent::Focused(true));
    assert_eq!(
        capture.on_window_event(&click(true)),
        vec![Action::Grab(true)]
    );
    assert!(capture.on_window_event(&click(false)).is_empty());
    assert_eq!(
        sent(&capture.on_window_event(&click(true))),
        vec![InputEvent::MouseButton {
            button: MouseButton::Left,
            pressed: true
        }]
    );
}

#[test]
fn the_wheel_goes_in_120ths() {
    let mut capture = allowed();
    assert_eq!(
        sent(&capture.on_window_event(&wheel(MouseScrollDelta::LineDelta(0.0, 1.0)))),
        vec![InputEvent::Wheel { dx: 0, dy: 120 }]
    );
    assert_eq!(
        sent(
            &capture.on_window_event(&wheel(MouseScrollDelta::PixelDelta(PhysicalPosition::new(
                0.0, 10.0
            ))))
        ),
        vec![InputEvent::Wheel { dx: 0, dy: 30 }]
    );
    assert!(
        capture
            .on_window_event(&wheel(MouseScrollDelta::PixelDelta(PhysicalPosition::new(
                0.1, 0.1
            ))))
            .is_empty()
    );
}

#[test]
fn escape_quits_only_when_watching() {
    let mut watching = InputCapture::new();
    assert_eq!(
        watching.key(PhysicalKey::Code(KeyCode::Escape), true, false),
        vec![Action::Quit]
    );
    let mut playing = allowed();
    assert_eq!(
        sent(&playing.key(PhysicalKey::Code(KeyCode::Escape), true, false)),
        vec![InputEvent::Key {
            code: 1,
            pressed: true
        }]
    );
    let actions = playing.set_allowed(Allowed::default());
    assert_eq!(actions, vec![Action::Send(InputEvent::ReleaseAll)]);
    let _ = playing.on_window_event(&WindowEvent::Resized(PhysicalSize::new(10, 10)));
}
