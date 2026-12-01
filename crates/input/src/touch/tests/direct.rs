use super::*;

#[test]
fn direct_touches_go_to_the_finger_inside_the_letterbox() {
    let mut touch = TouchMapper::new(config());
    touch.set_view(1000, 1000);
    touch.set_host_frame(1920, 1080);
    touch.set_mode(TouchMode::Direct);
    let rect = touch.video_rect().expect("rectangle");
    assert_eq!(
        (rect.x, rect.y, rect.width, rect.height),
        (0.0, 218.75, 1000.0, 562.5)
    );

    let mut out = touch.on_touch(TouchAction::Down, &[p(0, 500.0, 500.0)], 0);
    assert_eq!(out, vec![abs(32768, 32768)]);
    out = touch.on_touch(TouchAction::Up, &[p(0, 500.0, 500.0)], 50);
    assert_eq!(out, click(MouseButton::Left));

    let edges = [
        ((500.0, 100.0), abs(32768, 0)),
        ((500.0, 218.75), abs(32768, 0)),
        ((0.0, 900.0), abs(0, 65535)),
        ((1000.0, 781.25), abs(65535, 65535)),
        ((-50.0, 500.0), abs(0, 32768)),
    ];
    for (index, ((x, y), expected)) in edges.into_iter().enumerate() {
        let at = 1000 + index as u64 * 1000;
        let out = touch.on_touch(TouchAction::Down, &[p(0, x, y)], at);
        assert_eq!(out, vec![expected], "({x}, {y})");
        touch.on_touch(TouchAction::Up, &[p(0, x, y)], at + 10);
    }
}

#[test]
fn a_video_rect_from_the_app_wins() {
    let mut touch = mapper(TouchMode::Direct);
    touch.set_video_rect(Some(VideoRect {
        x: -480.0,
        y: -270.0,
        width: 1920.0,
        height: 1080.0,
    }));
    assert_eq!(
        touch.on_touch(TouchAction::Down, &[p(0, 480.0, 270.0)], 0),
        vec![abs(32768, 32768)]
    );
    touch.on_touch(TouchAction::Up, &[p(0, 480.0, 270.0)], 10);
    touch.set_mode(TouchMode::Trackpad);
    touch.on_touch(TouchAction::Down, &[p(0, 0.0, 0.0)], 100);
    assert_eq!(
        touch.on_touch(TouchAction::Move, &[p(0, 10.0, 0.0)], 110),
        vec![InputEvent::MouseMove { dx: 10, dy: 0 }]
    );
    touch.set_video_rect(Some(VideoRect {
        x: 0.0,
        y: 0.0,
        width: 0.0,
        height: 10.0,
    }));
    assert_eq!(
        touch.video_rect(),
        Some(VideoRect::fit((1920, 1080), (960, 540)))
    );
}

#[test]
fn direct_drag_holds_the_left_button() {
    let mut touch = mapper(TouchMode::Direct);
    assert_eq!(
        touch.on_touch(TouchAction::Down, &[p(0, 480.0, 270.0)], 0),
        vec![abs(32768, 32768)]
    );
    assert!(
        touch
            .on_touch(TouchAction::Move, &[p(0, 484.0, 270.0)], 10)
            .is_empty()
    );
    assert_eq!(
        touch.on_touch(TouchAction::Move, &[p(0, 960.0, 270.0)], 20),
        vec![button(MouseButton::Left, true), abs(65535, 32768)]
    );
    assert_eq!(touch.next_deadline(), None, "no longer a long press");
    assert!(touch.tick(1000).is_empty());
    assert_eq!(
        touch.on_touch(TouchAction::Move, &[p(0, 0.0, 0.0)], 30),
        vec![abs(0, 0)]
    );
    assert_eq!(
        touch.on_touch(TouchAction::Up, &[p(0, 0.0, 0.0)], 40),
        vec![button(MouseButton::Left, false)]
    );
}

#[test]
fn a_direct_long_press_is_a_right_click() {
    let mut touch = mapper(TouchMode::Direct);
    touch.on_touch(TouchAction::Down, &[p(0, 480.0, 270.0)], 1000);
    assert_eq!(touch.next_deadline(), Some(1400));
    assert!(touch.tick(1399).is_empty());
    assert_eq!(touch.tick(1400), click(MouseButton::Right));
    assert_eq!(touch.next_deadline(), None);
    assert_eq!(
        touch.on_touch(TouchAction::Move, &[p(0, 0.0, 0.0)], 1500),
        vec![abs(0, 0)]
    );
    assert!(
        touch
            .on_touch(TouchAction::Up, &[p(0, 0.0, 0.0)], 1600)
            .is_empty()
    );

    touch.on_touch(TouchAction::Down, &[p(0, 480.0, 270.0)], 5000);
    assert_eq!(
        touch.on_touch(TouchAction::Up, &[p(0, 480.0, 270.0)], 5600),
        click(MouseButton::Right)
    );
}

#[test]
fn direct_without_a_frame_still_clicks() {
    let mut touch = TouchMapper::new(config());
    touch.set_mode(TouchMode::Direct);
    assert_eq!(touch.video_rect(), None);
    assert_eq!(
        tap(&mut touch, (10.0, 10.0), 0, 50),
        click(MouseButton::Left)
    );
}

#[test]
fn two_fingers_in_direct_mode_are_a_right_click_without_a_left_one() {
    let mut touch = mapper(TouchMode::Direct);
    let mut out = touch.on_touch(TouchAction::Down, &[p(0, 480.0, 270.0)], 0);
    assert_eq!(out, vec![abs(32768, 32768)]);
    let two = [p(0, 480.0, 270.0), p(1, 600.0, 270.0)];
    out = touch.on_touch(TouchAction::PointerDown(1), &two, 20);
    out.extend(touch.on_touch(TouchAction::PointerUp(1), &two, 80));
    out.extend(touch.on_touch(TouchAction::Up, &two[..1], 90));
    assert_eq!(out, click(MouseButton::Right));
    touch.on_touch(TouchAction::Down, &[p(0, 480.0, 270.0)], 1000);
    touch.on_touch(TouchAction::PointerDown(1), &two, 1010);
    assert_eq!(touch.next_deadline(), None);
    assert!(touch.tick(2000).is_empty());
}
