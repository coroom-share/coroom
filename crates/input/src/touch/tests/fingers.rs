use super::*;

#[test]
fn letterboxing_changes_the_scale() {
    let mut touch = TouchMapper::new(config());
    touch.set_view(1000, 1000);
    touch.set_host_frame(1920, 1080);
    touch.on_touch(TouchAction::Down, &[p(0, 0.0, 0.0)], 0);
    assert_eq!(
        touch.on_touch(TouchAction::Move, &[p(0, 100.0, 0.0)], 10),
        vec![InputEvent::MouseMove { dx: 192, dy: 0 }]
    );
    let mut bare = TouchMapper::new(config());
    bare.on_touch(TouchAction::Down, &[p(0, 0.0, 0.0)], 0);
    assert_eq!(
        bare.on_touch(TouchAction::Move, &[p(0, 0.0, 30.0)], 10),
        vec![InputEvent::MouseMove { dx: 0, dy: 30 }]
    );
}

#[test]
fn a_two_finger_tap_is_a_right_click() {
    let mut touch = mapper(TouchMode::Trackpad);
    let mut out = touch.on_touch(TouchAction::Down, &[p(0, 100.0, 100.0)], 0);
    out.extend(touch.on_touch(
        TouchAction::PointerDown(1),
        &[p(0, 100.0, 100.0), p(1, 200.0, 100.0)],
        30,
    ));
    out.extend(touch.on_touch(
        TouchAction::Move,
        &[p(0, 102.0, 101.0), p(1, 199.0, 102.0)],
        60,
    ));
    out.extend(touch.on_touch(
        TouchAction::PointerUp(0),
        &[p(0, 102.0, 101.0), p(1, 199.0, 102.0)],
        90,
    ));
    out.extend(touch.on_touch(TouchAction::Up, &[p(1, 199.0, 102.0)], 100));
    assert_eq!(out, click(MouseButton::Right), "a single right click");
    assert_eq!(
        tap(&mut touch, (10.0, 10.0), 200, 250),
        click(MouseButton::Left)
    );
}

#[test]
fn two_fingers_dragged_are_the_wheel_and_the_content_follows_them() {
    let mut touch = mapper(TouchMode::Trackpad);
    touch.on_touch(TouchAction::Down, &[p(0, 100.0, 100.0)], 0);
    touch.on_touch(
        TouchAction::PointerDown(1),
        &[p(0, 100.0, 100.0), p(1, 200.0, 100.0)],
        10,
    );
    assert_eq!(
        touch.on_touch(
            TouchAction::Move,
            &[p(0, 100.0, 110.0), p(1, 200.0, 110.0)],
            20
        ),
        vec![InputEvent::Wheel { dx: 0, dy: 60 }]
    );
    assert_eq!(
        touch.on_touch(
            TouchAction::Move,
            &[p(0, 120.0, 110.0), p(1, 220.0, 110.0)],
            30
        ),
        vec![InputEvent::Wheel { dx: -120, dy: 0 }]
    );
    assert!(
        touch
            .on_touch(
                TouchAction::PointerUp(1),
                &[p(0, 120.0, 110.0), p(1, 220.0, 110.0)],
                40
            )
            .is_empty()
    );
    assert!(
        touch
            .on_touch(TouchAction::Move, &[p(0, 300.0, 300.0)], 50)
            .is_empty()
    );
    assert!(
        touch
            .on_touch(TouchAction::Up, &[p(0, 300.0, 300.0)], 60)
            .is_empty()
    );
}

#[test]
fn a_pinch_is_neither_a_click_nor_the_wheel() {
    let mut touch = mapper(TouchMode::Trackpad);
    let mut out = touch.on_touch(TouchAction::Down, &[p(0, 100.0, 100.0)], 0);
    out.extend(touch.on_touch(
        TouchAction::PointerDown(1),
        &[p(0, 100.0, 100.0), p(1, 200.0, 100.0)],
        10,
    ));
    out.extend(touch.on_touch(
        TouchAction::Move,
        &[p(0, 80.0, 100.0), p(1, 220.0, 100.0)],
        20,
    ));
    out.extend(touch.on_touch(
        TouchAction::PointerUp(0),
        &[p(0, 80.0, 100.0), p(1, 220.0, 100.0)],
        30,
    ));
    out.extend(touch.on_touch(TouchAction::Up, &[p(1, 220.0, 100.0)], 40));
    assert!(out.is_empty(), "{out:?}");
}

#[test]
fn pointer_ids_are_followed_whatever_their_order() {
    let mut touch = mapper(TouchMode::Trackpad);
    let mut out = touch.on_touch(TouchAction::Down, &[p(3, 100.0, 100.0)], 0);
    out.extend(touch.on_touch(
        TouchAction::PointerDown(0),
        &[p(0, 200.0, 100.0), p(3, 100.0, 100.0)],
        10,
    ));
    out.extend(touch.on_touch(
        TouchAction::Move,
        &[p(3, 101.0, 100.0), p(0, 201.0, 100.0)],
        20,
    ));
    out.extend(touch.on_touch(
        TouchAction::Move,
        &[p(0, 201.0, 101.0), p(3, 101.0, 101.0)],
        30,
    ));
    out.extend(touch.on_touch(TouchAction::Move, &[p(9, 900.0, 900.0)], 35));
    out.extend(touch.on_touch(
        TouchAction::PointerUp(3),
        &[p(0, 201.0, 101.0), p(3, 101.0, 101.0)],
        40,
    ));
    out.extend(touch.on_touch(TouchAction::Up, &[p(0, 201.0, 101.0)], 50));
    assert_eq!(out, click(MouseButton::Right));
}

#[test]
fn three_fingers_do_nothing() {
    let mut touch = mapper(TouchMode::Trackpad);
    let mut out = touch.on_touch(TouchAction::Down, &[p(0, 0.0, 0.0)], 0);
    let two = [p(0, 0.0, 0.0), p(1, 50.0, 0.0)];
    out.extend(touch.on_touch(TouchAction::PointerDown(1), &two, 10));
    let three = [p(0, 0.0, 0.0), p(1, 50.0, 0.0), p(2, 100.0, 0.0)];
    out.extend(touch.on_touch(TouchAction::PointerDown(2), &three, 20));
    let moved = [p(0, 0.0, 90.0), p(1, 50.0, 90.0), p(2, 100.0, 90.0)];
    out.extend(touch.on_touch(TouchAction::Move, &moved, 30));
    out.extend(touch.on_touch(TouchAction::PointerUp(2), &moved, 40));
    out.extend(touch.on_touch(TouchAction::PointerUp(1), &moved[..2], 50));
    out.extend(touch.on_touch(TouchAction::Up, &moved[..1], 60));
    assert!(out.is_empty(), "{out:?}");
}
