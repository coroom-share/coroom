use super::*;

#[test]
fn a_second_finger_while_dragging_is_ignored() {
    let mut touch = mapper(TouchMode::Direct);
    touch.on_touch(TouchAction::Down, &[p(0, 0.0, 0.0)], 0);
    touch.on_touch(TouchAction::Move, &[p(0, 96.0, 0.0)], 10);
    let two = [p(0, 96.0, 0.0), p(1, 500.0, 500.0)];
    assert!(
        touch
            .on_touch(TouchAction::PointerDown(1), &two, 20)
            .is_empty()
    );
    assert!(
        touch
            .on_touch(TouchAction::Move, &[p(0, 96.0, 0.0), p(1, 0.0, 0.0)], 30)
            .is_empty()
    );
    assert_eq!(
        touch.on_touch(TouchAction::Move, &[p(0, 192.0, 0.0), p(1, 0.0, 0.0)], 40),
        vec![abs(13107, 0)]
    );
    assert_eq!(
        touch.on_touch(
            TouchAction::PointerUp(0),
            &[p(0, 192.0, 0.0), p(1, 0.0, 0.0)],
            50
        ),
        vec![button(MouseButton::Left, false)]
    );
    assert!(
        touch
            .on_touch(TouchAction::Move, &[p(1, 300.0, 0.0)], 60)
            .is_empty()
    );
    assert!(
        touch
            .on_touch(TouchAction::Up, &[p(1, 300.0, 0.0)], 70)
            .is_empty()
    );
}

#[test]
fn cancel_releases_without_clicking() {
    let mut touch = mapper(TouchMode::Direct);
    touch.on_touch(TouchAction::Down, &[p(0, 0.0, 0.0)], 0);
    touch.on_touch(TouchAction::Move, &[p(0, 96.0, 0.0)], 10);
    assert_eq!(
        touch.on_touch(TouchAction::Cancel, &[p(0, 96.0, 0.0)], 20),
        vec![button(MouseButton::Left, false)]
    );
    touch.on_touch(TouchAction::Down, &[p(0, 0.0, 0.0)], 100);
    assert!(touch.on_touch(TouchAction::Cancel, &[], 110).is_empty());
    assert_eq!(touch.next_deadline(), None);
    touch.set_mode(TouchMode::Trackpad);
    tap(&mut touch, (0.0, 0.0), 200, 220);
    touch.on_touch(TouchAction::Down, &[p(0, 0.0, 0.0)], 250);
    touch.on_touch(TouchAction::Cancel, &[], 260);
    touch.on_touch(TouchAction::Down, &[p(0, 0.0, 0.0)], 270);
    assert_eq!(touch.next_deadline(), None);
}

#[test]
fn a_lost_up_releases_before_the_next_gesture() {
    let mut touch = mapper(TouchMode::Direct);
    touch.on_touch(TouchAction::Down, &[p(0, 0.0, 0.0)], 0);
    touch.on_touch(TouchAction::Move, &[p(0, 96.0, 0.0)], 10);
    assert_eq!(
        touch.on_touch(TouchAction::Down, &[p(5, 480.0, 270.0)], 20),
        vec![button(MouseButton::Left, false), abs(32768, 32768)]
    );
    assert_eq!(
        touch.on_touch(TouchAction::Up, &[p(5, 480.0, 270.0)], 30),
        click(MouseButton::Left)
    );
    touch.on_touch(TouchAction::PointerDown(2), &[p(2, 0.0, 0.0)], 100);
    assert_eq!(
        touch.on_touch(TouchAction::Up, &[p(2, 0.0, 0.0)], 120),
        click(MouseButton::Left)
    );
}

#[test]
fn changing_mode_or_resetting_releases_the_button() {
    let mut touch = mapper(TouchMode::Trackpad);
    tap(&mut touch, (0.0, 0.0), 0, 20);
    touch.on_touch(TouchAction::Down, &[p(0, 0.0, 0.0)], 50);
    assert_eq!(touch.tick(150), vec![button(MouseButton::Left, true)]);
    assert_eq!(
        touch.set_mode(TouchMode::Direct),
        vec![button(MouseButton::Left, false)]
    );
    assert!(touch.set_mode(TouchMode::Direct).is_empty());
    assert_eq!(touch.mode(), TouchMode::Direct);
    assert!(
        touch
            .on_touch(TouchAction::Move, &[p(0, 400.0, 0.0)], 160)
            .is_empty()
    );
    assert!(
        touch
            .on_touch(TouchAction::Up, &[p(0, 400.0, 0.0)], 170)
            .is_empty()
    );

    touch.on_touch(TouchAction::Down, &[p(0, 0.0, 0.0)], 300);
    touch.on_touch(TouchAction::Move, &[p(0, 96.0, 0.0)], 310);
    assert_eq!(touch.reset(), vec![button(MouseButton::Left, false)]);
    assert!(touch.reset().is_empty());
}

#[test]
fn invalid_positions_are_ignored() {
    let mut touch = mapper(TouchMode::Trackpad);
    touch.on_touch(TouchAction::Down, &[p(0, 0.0, 0.0)], 0);
    assert!(
        touch
            .on_touch(TouchAction::Move, &[p(0, f32::NAN, 0.0)], 10)
            .is_empty()
    );
    assert_eq!(
        touch.on_touch(TouchAction::Move, &[p(0, 10.0, 0.0)], 20),
        vec![InputEvent::MouseMove { dx: 20, dy: 0 }]
    );
    let mut other = mapper(TouchMode::Direct);
    assert!(
        other
            .on_touch(TouchAction::Down, &[p(0, f32::INFINITY, 0.0)], 0)
            .is_empty()
    );
    assert_eq!(other.next_deadline(), None);
    assert!(
        other
            .on_touch(TouchAction::Up, &[p(0, 0.0, 0.0)], 10)
            .is_empty()
    );
}
