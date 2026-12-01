use super::*;

#[test]
fn tap_then_drag_holds_the_left_button() {
    let mut touch = mapper(TouchMode::Trackpad);
    assert_eq!(
        tap(&mut touch, (100.0, 100.0), 0, 60),
        click(MouseButton::Left)
    );
    assert!(
        touch
            .on_touch(TouchAction::Down, &[p(0, 100.0, 100.0)], 260)
            .is_empty()
    );
    assert_eq!(touch.next_deadline(), Some(360));
    assert_eq!(
        touch.on_touch(TouchAction::Move, &[p(0, 120.0, 100.0)], 280),
        vec![
            button(MouseButton::Left, true),
            InputEvent::MouseMove { dx: 40, dy: 0 }
        ]
    );
    assert_eq!(touch.next_deadline(), None);
    assert_eq!(
        touch.on_touch(TouchAction::Move, &[p(0, 120.0, 110.0)], 300),
        vec![InputEvent::MouseMove { dx: 0, dy: 20 }]
    );
    assert_eq!(
        touch.on_touch(TouchAction::Up, &[p(0, 120.0, 110.0)], 320),
        vec![button(MouseButton::Left, false)]
    );
}

#[test]
fn tap_then_hold_still_holds_the_left_button_on_tick() {
    let mut touch = mapper(TouchMode::Trackpad);
    tap(&mut touch, (100.0, 100.0), 0, 60);
    touch.on_touch(TouchAction::Down, &[p(0, 100.0, 100.0)], 100);
    assert!(touch.tick(199).is_empty(), "before `tap_timeout`");
    assert_eq!(touch.tick(200), vec![button(MouseButton::Left, true)]);
    assert!(touch.tick(250).is_empty());
    assert_eq!(
        touch.on_touch(TouchAction::Move, &[p(0, 103.0, 100.0)], 260),
        vec![InputEvent::MouseMove { dx: 6, dy: 0 }]
    );
    assert_eq!(
        touch.on_touch(TouchAction::Up, &[p(0, 103.0, 100.0)], 300),
        vec![button(MouseButton::Left, false)]
    );
}

#[test]
fn a_quick_second_tap_is_a_second_click() {
    let mut touch = mapper(TouchMode::Trackpad);
    let mut out = tap(&mut touch, (100.0, 100.0), 0, 60);
    out.extend(tap(&mut touch, (100.0, 100.0), 150, 200));
    let mut double = click(MouseButton::Left);
    double.extend(click(MouseButton::Left));
    assert_eq!(out, double, "double click");
    touch.on_touch(TouchAction::Down, &[p(0, 100.0, 100.0)], 501);
    assert_eq!(touch.next_deadline(), None);
    assert_eq!(
        touch.on_touch(TouchAction::Move, &[p(0, 110.0, 100.0)], 520),
        vec![InputEvent::MouseMove { dx: 20, dy: 0 }]
    );
    assert!(
        touch
            .on_touch(TouchAction::Up, &[p(0, 110.0, 100.0)], 540)
            .is_empty()
    );
}
