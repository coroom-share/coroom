use super::*;

#[test]
fn push_to_talk_works_with_the_video_behind() {
    let mut capture = allowed();
    capture.set_push_to_talk(Some(KeyCode::F12));
    assert!(capture.set_in_front(true).is_empty());
    assert!(
        !capture
            .set_in_front(false)
            .contains(&Action::PushToTalk(false))
    );
    let key = |code| PhysicalKey::Code(code);
    assert_eq!(
        capture.push_to_talk_key(key(KeyCode::F12), true, false),
        Some(vec![Action::PushToTalk(true)])
    );
    assert_eq!(
        capture.push_to_talk_key(key(KeyCode::F12), true, true),
        Some(Vec::new()),
        "the repeat does not count (and it is not the UI's)"
    );
    assert_eq!(
        capture.push_to_talk_key(key(KeyCode::KeyW), true, false),
        None
    );
    assert_eq!(
        capture.push_to_talk_key(key(KeyCode::KeyI), true, false),
        None
    );
    assert!(capture.set_in_front(true).is_empty());
    assert_eq!(
        press(&mut capture, KeyCode::F12, false),
        vec![Action::PushToTalk(false)]
    );
    assert_eq!(
        press(&mut capture, KeyCode::F12, true),
        vec![Action::PushToTalk(true)]
    );
    assert!(
        capture
            .set_in_front(false)
            .contains(&Action::PushToTalk(false))
    );
    assert_eq!(
        capture.push_to_talk_key(key(KeyCode::F12), false, false),
        Some(Vec::new())
    );
    capture.set_push_to_talk(None);
    assert_eq!(
        capture.push_to_talk_key(key(KeyCode::F12), true, false),
        None
    );
}

#[test]
fn covering_the_video_releases_keys_cursor_and_push_to_talk() {
    let mut capture = allowed();
    capture.set_push_to_talk(Some(KeyCode::F12));
    assert!(capture.set_in_front(true).is_empty(), "nothing to release");
    capture.set_immersive(true);
    press(&mut capture, KeyCode::KeyW, true);
    press(&mut capture, KeyCode::F12, true);
    let covered = capture.set_in_front(false);
    assert_eq!(
        covered,
        vec![
            Action::Send(InputEvent::ReleaseAll),
            Action::PushToTalk(false),
            Action::Grab(false)
        ]
    );
    assert!(capture.set_in_front(false).is_empty(), "only when covered");
    assert!(
        capture.set_in_front(true).is_empty(),
        "coming back releases nothing"
    );
    assert!(capture.forwarding(), "permission and forwarding stay");
}

#[test]
fn the_interface_can_switch_modes_and_rename_shortcuts() {
    let mut capture = allowed();
    let actions = capture.set_immersive(true);
    assert!(actions.contains(&Action::Grab(true)), "{actions:?}");
    assert_eq!(capture.mode(), CaptureMode::Immersive);
    assert!(capture.set_immersive(true).is_empty(), "it already was");
    assert!(capture.set_immersive(false).contains(&Action::Grab(false)));
    capture.set_shortcuts(ShortcutKeys {
        overlay: KeyCode::KeyK,
        ..ShortcutKeys::default()
    });
    let key = |capture: &mut InputCapture, code: KeyCode, pressed: bool| {
        capture.key(PhysicalKey::Code(code), pressed, false)
    };
    key(&mut capture, KeyCode::ControlLeft, true);
    key(&mut capture, KeyCode::AltLeft, true);
    assert_eq!(
        key(&mut capture, KeyCode::KeyK, true),
        vec![Action::ToggleOverlay]
    );
    assert!(
        !key(&mut capture, KeyCode::KeyS, true).contains(&Action::ToggleOverlay),
        "S is no longer the shortcut"
    );
    assert_eq!(
        key(&mut capture, KeyCode::KeyC, true),
        vec![Action::ToggleChat]
    );
}

#[test]
fn nothing_is_sent_without_permission() {
    let mut capture = InputCapture::new();
    assert!(capture.on_window_event(&click(true)).is_empty());
    assert!(capture.on_mouse_motion(5.0, 5.0).is_empty());
    assert_eq!(capture.status_label(), "view only");
    assert_eq!(
        Allowed {
            keyboard_mouse: false,
            gamepad_slot: Some(2)
        }
        .label(),
        "gamepad in slot 2"
    );
}

#[test]
fn desktop_mode_sends_positions_inside_the_video() {
    let mut capture = allowed();
    let moved = |capture: &mut InputCapture, x: f64, y: f64| {
        sent(&capture.on_window_event(&WindowEvent::CursorMoved {
            device_id: device(),
            position: PhysicalPosition::new(x, y),
        }))
    };
    assert_eq!(
        moved(&mut capture, 0.0, 218.75),
        vec![InputEvent::MouseMoveAbsolute { x: 0, y: 0 }]
    );
    assert_eq!(
        moved(&mut capture, 1000.0, 1000.0),
        vec![InputEvent::MouseMoveAbsolute { x: 65535, y: 65535 }]
    );
    assert_eq!(
        moved(&mut capture, 500.0, 500.0),
        vec![InputEvent::MouseMoveAbsolute { x: 32768, y: 32768 }]
    );
    assert!(
        capture.on_mouse_motion(3.0, 4.0).is_empty(),
        "only in immersive"
    );
}
