use super::*;

mod pads;

const ONE: GuestId = GuestId(1);
const TWO: GuestId = GuestId(2);

#[test]
fn input_sink_is_send_and_object_safe() {
    fn assert_send<T: Send + ?Sized>() {}
    assert_send::<dyn InputSink>();
    let mut sink: Box<dyn InputSink> = Box::new(RecordingSink::new());
    let event = InputEvent::Key {
        code: 30,
        pressed: true,
    };
    assert_eq!(sink.inject(&event, ONE), Ok(()));
    assert_eq!(sink.release_all(ONE), Ok(()));
}

#[test]
fn shared_keys_are_released_by_the_last_holder() {
    let mut pressed = PressedKeys::default();
    assert!(pressed.key(ONE, 30, true), "first press");
    assert!(!pressed.key(TWO, 30, true), "it was already pressed");
    assert!(!pressed.key(ONE, 30, false), "the other one still holds it");
    assert!(pressed.key(TWO, 30, false), "the last one releases it");
    assert!(!pressed.key(TWO, 30, false), "releasing twice does nothing");

    assert!(pressed.key(ONE, 17, true));
    assert!(pressed.key(ONE, 31, true));
    assert!(!pressed.key(TWO, 31, true));
    assert!(pressed.button(ONE, MouseButton::Left, true));
    let (keys, buttons) = pressed.release_guest(ONE);
    assert_eq!(keys, vec![17], "guest 2 still holds 31");
    assert_eq!(buttons, vec![MouseButton::Left]);
    let (keys, _) = pressed.release_guest(TWO);
    assert_eq!(keys, vec![31]);
}

#[test]
fn the_last_pressed_key_repeats_at_the_system_cadence() {
    let mut repeat = KeyRepeat::from_windows_settings(1, 31);
    assert_eq!(repeat.delay, Duration::from_millis(500));
    assert!(
        (32..=34).contains(&repeat.interval.as_millis()),
        "{repeat:?}"
    );
    let slow = KeyRepeat::from_windows_settings(0, 0);
    assert_eq!(slow.delay, Duration::from_millis(250));
    assert_eq!(slow.interval, Duration::from_millis(400));
    let clamped = KeyRepeat::from_windows_settings(9, 99);
    assert_eq!(clamped.delay, Duration::from_millis(1000));
    assert_eq!(clamped.interval, slow.interval.min(clamped.interval));

    let t0 = Instant::now();
    assert_eq!(repeat.due(t0), None, "no repeat without a key");
    repeat.pressed(codes::KEY_A, t0);
    assert_eq!(repeat.next(), Some(t0 + Duration::from_millis(500)));
    assert_eq!(repeat.due(t0 + Duration::from_millis(499)), None);
    assert_eq!(
        repeat.due(t0 + Duration::from_millis(500)),
        Some(codes::KEY_A)
    );
    assert_eq!(
        repeat.due(t0 + Duration::from_millis(501)),
        None,
        "one per deadline"
    );
    assert_eq!(
        repeat.due(t0 + Duration::from_millis(500) + repeat.interval),
        Some(codes::KEY_A)
    );
    let late = t0 + Duration::from_secs(3);
    assert_eq!(repeat.due(late), Some(codes::KEY_A));
    assert_eq!(repeat.due(late + Duration::from_millis(1)), None);
    assert!(repeat.next().unwrap() > late);

    repeat.pressed(codes::KEY_S, late);
    assert_eq!(repeat.due(late + Duration::from_millis(100)), None);
    repeat.released(codes::KEY_A);
    assert_eq!(
        repeat.due(late + Duration::from_millis(500)),
        Some(codes::KEY_S)
    );
    repeat.released(codes::KEY_S);
    assert_eq!(repeat.next(), None);

    repeat.pressed(codes::KEY_A, late);
    assert_eq!(repeat.next(), Some(late + Duration::from_millis(500)));
    repeat.pressed(codes::KEY_LEFTSHIFT, late);
    assert_eq!(repeat.next(), None, "Shift stops the repeat of A");
    assert_eq!(repeat.due(late + Duration::from_secs(1)), None);
    repeat.pressed(codes::KEY_CAPSLOCK, late);
    assert_eq!(repeat.next(), None);
    assert!(KeyRepeat::repeats(codes::KEY_SPACE) && !KeyRepeat::repeats(codes::KEY_LEFTMETA));
    repeat.pressed(codes::KEY_SPACE, late);
    repeat.clear();
    assert_eq!(repeat.next(), None);
}

#[test]
fn the_default_batch_counts_failures() {
    let mut sink = RecordingSink::new();
    let mut errors = Vec::new();
    let events = [
        InputEvent::Key {
            code: 30,
            pressed: true,
        },
        InputEvent::GamepadButton {
            slot: 2,
            button: GamepadButton::A,
            pressed: true,
        },
        InputEvent::MouseMove { dx: 1, dy: 1 },
    ];
    assert_eq!(sink.inject_batch(&events, ONE, &mut errors), 2);
    assert_eq!(errors, vec![InputError::NoSuchSlot(2)]);
    assert_eq!(sink.events_of(ONE).len(), 2);
    assert_eq!(sink.batch_sizes(), vec![3]);
    assert_eq!(sink.tick(Instant::now()), None);
}
