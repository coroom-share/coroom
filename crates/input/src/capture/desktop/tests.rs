use super::*;
use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event::DeviceId;

mod focus;
mod forwarding;
mod shortcuts;

fn device() -> DeviceId {
    DeviceId::dummy()
}

fn wheel(delta: MouseScrollDelta) -> WindowEvent {
    WindowEvent::MouseWheel {
        device_id: device(),
        delta,
        phase: winit::event::TouchPhase::Moved,
    }
}

fn click(pressed: bool) -> WindowEvent {
    WindowEvent::MouseInput {
        device_id: device(),
        state: if pressed {
            ElementState::Pressed
        } else {
            ElementState::Released
        },
        button: winit::event::MouseButton::Left,
    }
}

fn sent(actions: &[Action]) -> Vec<InputEvent> {
    actions
        .iter()
        .filter_map(|action| match action {
            Action::Send(event) => Some(*event),
            _ => None,
        })
        .collect()
}

fn allowed() -> InputCapture {
    let mut capture = InputCapture::new();
    capture.set_allowed(Allowed {
        keyboard_mouse: true,
        gamepad_slot: None,
    });
    capture.set_host_frame(1920, 1080);
    capture.set_window_size(1000, 1000);
    assert!(sent(&capture.on_window_event(&click(true))).is_empty());
    assert!(capture.on_window_event(&click(false)).is_empty());
    assert!(capture.forwarding());
    capture
}

fn press(capture: &mut InputCapture, code: KeyCode, pressed: bool) -> Vec<Action> {
    capture.key(PhysicalKey::Code(code), pressed, false)
}

fn release_shortcut(capture: &mut InputCapture) -> Vec<Action> {
    press(capture, KeyCode::ControlLeft, true);
    press(capture, KeyCode::AltLeft, true);
    let actions = press(capture, KeyCode::KeyR, true);
    assert!(
        press(capture, KeyCode::KeyR, false).is_empty(),
        "R is not sent"
    );
    press(capture, KeyCode::AltLeft, false);
    press(capture, KeyCode::ControlLeft, false);
    actions
}

fn moved(capture: &mut InputCapture, x: f64, y: f64) -> Vec<Action> {
    capture.on_window_event(&WindowEvent::CursorMoved {
        device_id: device(),
        position: PhysicalPosition::new(x, y),
    })
}

#[test]
fn altgr_is_not_the_alt_of_the_shortcuts() {
    let q = |capture: &mut InputCapture| press(capture, KeyCode::KeyQ, true);
    let quits = |actions: &[Action]| actions.contains(&Action::Quit);
    let altgr_q = vec![
        InputEvent::Key {
            code: 100,
            pressed: true,
        },
        InputEvent::Key {
            code: 16,
            pressed: true,
        },
    ];
    let mut windows = allowed();
    windows.set_modifiers(false, false);
    let mut out = sent(&press(&mut windows, KeyCode::AltRight, true));
    let actions = q(&mut windows);
    assert!(!quits(&actions));
    out.extend(sent(&actions));
    assert_eq!(out, altgr_q, "to the host, AltGr and Q without Ctrl");
    let mut leaked = allowed();
    press(&mut leaked, KeyCode::ControlLeft, true);
    press(&mut leaked, KeyCode::AltRight, true);
    leaked.set_modifiers(false, false);
    assert!(!quits(&q(&mut leaked)));
    let mut linux = allowed();
    press(&mut linux, KeyCode::ControlLeft, true);
    linux.set_modifiers(true, false);
    press(&mut linux, KeyCode::AltRight, true);
    assert!(!quits(&q(&mut linux)));
    let mut left = allowed();
    press(&mut left, KeyCode::ControlLeft, true);
    press(&mut left, KeyCode::AltLeft, true);
    left.set_modifiers(true, true);
    assert_eq!(
        q(&mut left),
        vec![Action::Send(InputEvent::ReleaseAll), Action::Quit]
    );
    let mut us = allowed();
    press(&mut us, KeyCode::ControlRight, true);
    press(&mut us, KeyCode::AltRight, true);
    us.set_modifiers(true, true);
    assert!(quits(&q(&mut us)));
    let mut unknown = allowed();
    press(&mut unknown, KeyCode::ControlLeft, true);
    press(&mut unknown, KeyCode::AltRight, true);
    assert!(!quits(&q(&mut unknown)));
}
