use super::*;

fn hat_of(wire: Wire) -> [u8; REPORT_LEN] {
    match wire {
        Wire::Hid(bytes) => bytes,
        Wire::Xusb(_) => panic!("the generic report was expected"),
    }
}

#[test]
fn the_pacer_caps_axes_at_500_hz_but_never_delays_buttons() {
    let t0 = Instant::now();
    let ms = |n: u64| t0 + Duration::from_millis(n);
    let mut pacer = ReportPacer::default();
    let neutral = PadReport::neutral();
    let mut pad = neutral;
    let hid = |pad: &PadReport| Wire::Hid(pad.to_bytes());

    let first = pacer.offer(hid(&pad), t0).expect("first");
    pacer.sent(first, t0);
    assert_eq!(
        pacer.offer(hid(&pad), ms(1)),
        None,
        "without changes nothing is sent"
    );
    assert_eq!(pacer.deadline(), None);

    let us = |n: u64| t0 + Duration::from_micros(n);
    pad.set_axis(GamepadAxis::LeftX, 100);
    assert_eq!(pacer.offer(hid(&pad), us(500)), None);
    pad.set_axis(GamepadAxis::LeftX, 200);
    assert_eq!(pacer.offer(hid(&pad), ms(1)), None);
    assert_eq!(pacer.deadline(), Some(ms(2)));
    assert_eq!(pacer.take_due(us(1_500)), None);
    let due = pacer.take_due(ms(2)).expect("due at 2 ms");
    assert_eq!(hat_of(due), pad.to_bytes(), "the last value");
    pacer.sent(due, ms(2));
    assert_eq!(pacer.deadline(), None);

    pad.set_axis(GamepadAxis::LeftX, 300);
    assert_eq!(pacer.offer(hid(&pad), us(2_500)), None);
    pad.set_button(GamepadButton::A, true);
    let now = pacer.offer(hid(&pad), us(2_500)).expect("button");
    assert_eq!(hat_of(now), pad.to_bytes());
    assert_eq!(pacer.deadline(), None, "the pending one was included");
    pacer.sent(now, us(2_500));
    pad.set_button(GamepadButton::A, false);
    assert!(
        pacer.offer(hid(&pad), ms(5)).is_some(),
        "releasing does not wait either"
    );
    pacer.sent(hid(&pad), ms(5));

    pad.set_button(GamepadButton::DPadUp, true);
    assert!(pacer.offer(hid(&pad), ms(6)).is_some());
    let mut xusb = ReportPacer::default();
    let mut xpad = PadReport::neutral();
    xusb.sent(Wire::Xusb(xpad.to_xusb().to_bytes()), t0);
    xpad.set_axis(GamepadAxis::RightX, 10);
    assert_eq!(
        xusb.offer(Wire::Xusb(xpad.to_xusb().to_bytes()), ms(1)),
        None
    );
    xpad.set_button(GamepadButton::DPadUp, true);
    assert!(
        xusb.offer(Wire::Xusb(xpad.to_xusb().to_bytes()), ms(1))
            .is_some()
    );

    let mut pacer = ReportPacer::default();
    pacer.sent(hid(&neutral), t0);
    let mut moved = neutral;
    moved.set_axis(GamepadAxis::LeftY, 9);
    assert_eq!(pacer.offer(hid(&moved), ms(1)), None);
    assert_eq!(pacer.offer(hid(&neutral), ms(2)), None);
    assert_eq!(pacer.deadline(), None);
}

#[test]
fn the_pacer_repeats_the_last_report_while_nothing_changes() {
    let t0 = Instant::now();
    let ms = |n: u64| t0 + Duration::from_millis(n);
    let keepalive = Duration::from_millis(250);
    let mut pacer = ReportPacer::default();
    assert_eq!(pacer.keepalive_deadline(keepalive), None, "nothing sent");

    let mut pad = PadReport::neutral();
    let first = pacer.offer(Wire::Hid(pad.to_bytes()), t0).unwrap();
    pacer.sent(first, t0);
    assert_eq!(pacer.keepalive_deadline(keepalive), Some(ms(250)));
    assert_eq!(pacer.take_keepalive(ms(249), keepalive), None);
    assert_eq!(pacer.take_keepalive(ms(250), keepalive), Some(first));
    pacer.sent(first, ms(250));
    assert_eq!(pacer.keepalive_deadline(keepalive), Some(ms(500)));

    pad.set_axis(GamepadAxis::LeftX, 10);
    assert_eq!(pacer.offer(Wire::Hid(pad.to_bytes()), ms(251)), None);
    assert_eq!(pacer.keepalive_deadline(keepalive), None);
    assert_eq!(pacer.take_keepalive(ms(600), keepalive), None);
    assert_eq!(pacer.take_due(ms(600)), Some(Wire::Hid(pad.to_bytes())));
}
