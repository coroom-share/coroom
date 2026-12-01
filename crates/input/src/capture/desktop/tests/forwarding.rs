use super::*;

#[test]
fn a_new_permission_forwards_nothing_until_a_click_on_the_video() {
    let mut capture = InputCapture::new();
    capture.set_host_frame(1920, 1080);
    capture.set_window_size(1000, 1000);
    let granted = capture.set_allowed(Allowed {
        keyboard_mouse: true,
        gamepad_slot: None,
    });
    assert!(granted.is_empty(), "{granted:?}");
    assert!(!capture.forwarding());
    assert!(press(&mut capture, KeyCode::KeyW, true).is_empty());
    assert!(moved(&mut capture, 500.0, 500.0).is_empty());
    assert!(
        capture
            .on_window_event(&wheel(MouseScrollDelta::LineDelta(0.0, 1.0)))
            .is_empty()
    );
    assert_eq!(
        capture.on_window_event(&click(true)),
        vec![Action::Send(InputEvent::MouseMoveAbsolute {
            x: 32768,
            y: 32768
        })]
    );
    assert!(capture.on_window_event(&click(false)).is_empty());
    assert!(capture.forwarding());
    assert_eq!(
        sent(&press(&mut capture, KeyCode::KeyA, true)),
        vec![InputEvent::Key {
            code: 30,
            pressed: true
        }]
    );
    assert_eq!(
        sent(&capture.on_window_event(&click(true))),
        vec![InputEvent::MouseButton {
            button: MouseButton::Left,
            pressed: true
        }]
    );
}

#[test]
fn the_release_shortcut_stops_forwarding_and_keeps_the_permission() {
    let mut capture = allowed();
    press(&mut capture, KeyCode::KeyW, true);
    capture.on_window_event(&click(true));
    assert_eq!(
        release_shortcut(&mut capture),
        vec![Action::Send(InputEvent::ReleaseAll)],
        "the host releases what is held"
    );
    assert!(!capture.forwarding());
    assert!(capture.allowed().keyboard_mouse, "the permission stays");
    assert!(press(&mut capture, KeyCode::KeyW, false).is_empty());
    assert!(capture.on_window_event(&click(false)).is_empty());
    assert!(press(&mut capture, KeyCode::KeyD, true).is_empty());
    assert!(moved(&mut capture, 500.0, 500.0).is_empty());
    assert!(
        release_shortcut(&mut capture).is_empty(),
        "it was already released"
    );
    assert_eq!(
        sent(&capture.on_window_event(&click(true))),
        vec![InputEvent::MouseMoveAbsolute { x: 32768, y: 32768 }]
    );
    assert!(capture.on_window_event(&click(false)).is_empty());
    assert!(capture.forwarding());
    assert!(capture.set_immersive(true).contains(&Action::Grab(true)));
    assert_eq!(
        release_shortcut(&mut capture),
        vec![Action::Send(InputEvent::ReleaseAll), Action::Grab(false)]
    );
    assert_eq!(capture.mode(), CaptureMode::Immersive);
    assert!(capture.on_mouse_motion(4.0, 4.0).is_empty());
    assert_eq!(
        capture.on_window_event(&click(true)),
        vec![Action::Grab(true)]
    );
    assert!(capture.on_window_event(&click(false)).is_empty());
    assert!(!capture.on_mouse_motion(4.0, 4.0).is_empty());
}

#[test]
fn revoking_the_permission_while_captured_releases_everything() {
    let mut capture = allowed();
    capture.set_immersive(true);
    press(&mut capture, KeyCode::KeyW, true);
    let revoked = capture.set_allowed(Allowed::default());
    assert_eq!(
        revoked,
        vec![Action::Send(InputEvent::ReleaseAll), Action::Grab(false)]
    );
    assert!(!capture.forwarding());
    assert!(capture.on_mouse_motion(3.0, 3.0).is_empty());
    capture.set_allowed(Allowed {
        keyboard_mouse: true,
        gamepad_slot: None,
    });
    assert!(!capture.forwarding());
    assert!(press(&mut capture, KeyCode::KeyW, true).is_empty());
    assert_eq!(
        capture.on_window_event(&click(true)),
        vec![Action::Grab(true)]
    );
    assert!(capture.forwarding());
}

#[test]
fn losing_focus_releases_forwarding_until_the_next_click() {
    let mut capture = allowed();
    press(&mut capture, KeyCode::KeyW, true);
    assert_eq!(
        capture.on_window_event(&WindowEvent::Focused(false)),
        vec![Action::Send(InputEvent::ReleaseAll)]
    );
    assert!(
        capture
            .on_window_event(&WindowEvent::Focused(true))
            .is_empty()
    );
    assert!(!capture.forwarding());
    assert!(press(&mut capture, KeyCode::KeyW, true).is_empty());
    assert!(moved(&mut capture, 500.0, 500.0).is_empty());
    assert!(!sent(&capture.on_window_event(&click(true))).is_empty());
    assert!(capture.forwarding());
}

#[test]
fn releasing_held_keys_keeps_forwarding() {
    let mut capture = allowed();
    capture.set_immersive(true);
    press(&mut capture, KeyCode::KeyW, true);
    assert_eq!(
        capture.release_held(),
        vec![Action::Send(InputEvent::ReleaseAll), Action::Grab(false)]
    );
    assert!(
        capture.forwarding(),
        "typing in the chat does not release forwarding"
    );
    assert!(!sent(&press(&mut capture, KeyCode::KeyW, true)).is_empty());
}

#[test]
fn releasing_held_keys_closes_push_to_talk() {
    let mut capture = allowed();
    capture.set_push_to_talk(Some(KeyCode::F12));
    assert_eq!(
        press(&mut capture, KeyCode::F12, true),
        vec![Action::PushToTalk(true)]
    );
    let released = capture.release_held();
    assert!(
        released.contains(&Action::PushToTalk(false)),
        "{released:?}"
    );
    assert!(
        !capture.release_held().contains(&Action::PushToTalk(false)),
        "only once"
    );
    assert!(capture.forwarding());
    assert_eq!(
        press(&mut capture, KeyCode::F12, true),
        vec![Action::PushToTalk(true)],
        "the next press opens the microphone again"
    );
}
