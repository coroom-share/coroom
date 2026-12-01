use super::*;

mod direct;
mod drag;
mod edge;
mod fingers;

fn config() -> TouchConfig {
    TouchConfig::new(8.0, 100, 400, 300)
}

fn mapper(mode: TouchMode) -> TouchMapper {
    let mut touch = TouchMapper::new(config());
    touch.set_view(960, 540);
    touch.set_host_frame(1920, 1080);
    assert!(touch.set_mode(mode).is_empty());
    touch
}

fn p(id: i32, x: f32, y: f32) -> TouchPointer {
    TouchPointer { id, x, y }
}

fn button(button: MouseButton, pressed: bool) -> InputEvent {
    InputEvent::MouseButton { button, pressed }
}

fn click(which: MouseButton) -> Vec<InputEvent> {
    vec![button(which, true), button(which, false)]
}

fn abs(x: u16, y: u16) -> InputEvent {
    InputEvent::MouseMoveAbsolute { x, y }
}

fn tap(touch: &mut TouchMapper, at: (f32, f32), from: u64, to: u64) -> Vec<InputEvent> {
    let mut out = touch.on_touch(TouchAction::Down, &[p(0, at.0, at.1)], from);
    out.extend(touch.on_touch(TouchAction::Up, &[p(0, at.0, at.1)], to));
    out
}

#[test]
fn android_actions_are_understood() {
    assert_eq!(TouchAction::from_android(0, 0), Some(TouchAction::Down));
    assert_eq!(TouchAction::from_android(1, 0), Some(TouchAction::Up));
    assert_eq!(TouchAction::from_android(2, 0), Some(TouchAction::Move));
    assert_eq!(TouchAction::from_android(3, 0), Some(TouchAction::Cancel));
    assert_eq!(
        TouchAction::from_android(5, 7),
        Some(TouchAction::PointerDown(7))
    );
    assert_eq!(
        TouchAction::from_android(6, 7),
        Some(TouchAction::PointerUp(7))
    );
    assert_eq!(TouchAction::from_android(7, 0), None);
    assert_eq!(TouchAction::from_android(8, 0), None);
}

#[test]
fn a_tap_is_a_left_click_without_moving_the_cursor() {
    let mut touch = mapper(TouchMode::Trackpad);
    assert_eq!(
        tap(&mut touch, (100.0, 100.0), 1000, 1080),
        click(MouseButton::Left)
    );
    let mut out = touch.on_touch(TouchAction::Down, &[p(0, 50.0, 50.0)], 5000);
    out.extend(touch.on_touch(TouchAction::Move, &[p(0, 55.0, 53.0)], 5020));
    out.extend(touch.on_touch(TouchAction::Up, &[p(0, 54.0, 55.0)], 5060));
    assert_eq!(out, click(MouseButton::Left));
    assert_eq!(touch.next_deadline(), None);
}

#[test]
fn a_long_still_touch_is_not_a_click_in_the_trackpad() {
    let mut touch = mapper(TouchMode::Trackpad);
    assert!(
        touch
            .on_touch(TouchAction::Down, &[p(0, 10.0, 10.0)], 0)
            .is_empty()
    );
    assert_eq!(
        touch.next_deadline(),
        None,
        "the trackpad waits for nothing"
    );
    assert!(touch.tick(1000).is_empty());
    assert!(
        touch
            .on_touch(TouchAction::Up, &[p(0, 10.0, 10.0)], 400)
            .is_empty()
    );
}

#[test]
fn one_finger_moves_the_cursor_in_host_pixels() {
    let mut touch = mapper(TouchMode::Trackpad);
    assert!(
        touch
            .on_touch(TouchAction::Down, &[p(0, 100.0, 100.0)], 0)
            .is_empty()
    );
    assert!(
        touch
            .on_touch(TouchAction::Move, &[p(0, 105.0, 100.0)], 10)
            .is_empty()
    );
    assert_eq!(
        touch.on_touch(TouchAction::Move, &[p(0, 110.0, 97.0)], 20),
        vec![InputEvent::MouseMove { dx: 20, dy: -6 }]
    );
    assert!(
        touch
            .on_touch(TouchAction::Move, &[p(0, 110.25, 97.0)], 30)
            .is_empty()
    );
    assert_eq!(
        touch.on_touch(TouchAction::Move, &[p(0, 110.5, 97.0)], 40),
        vec![InputEvent::MouseMove { dx: 1, dy: 0 }]
    );
    assert!(
        touch
            .on_touch(TouchAction::Up, &[p(0, 110.5, 97.0)], 50)
            .is_empty()
    );

    touch.set_config(TouchConfig {
        sensitivity: 1.5,
        ..config()
    });
    touch.on_touch(TouchAction::Down, &[p(0, 0.0, 0.0)], 1000);
    assert_eq!(
        touch.on_touch(TouchAction::Move, &[p(0, 10.0, 0.0)], 1010),
        vec![InputEvent::MouseMove { dx: 30, dy: 0 }]
    );
}
