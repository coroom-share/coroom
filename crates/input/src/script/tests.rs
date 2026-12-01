use super::*;
use std::cell::RefCell;

struct Collect {
    events: RefCell<Vec<(Instant, InputEvent)>>,
    allowed: Allowed,
}

impl ScriptTarget for Collect {
    fn send(&self, event: InputEvent) {
        self.events.borrow_mut().push((Instant::now(), event));
    }
    fn allowed(&self) -> Allowed {
        self.allowed
    }
    fn stopped(&self) -> bool {
        false
    }
}

const EXAMPLE: &str = r#"{
    "steps": [
        { "wait_permissions": { "keyboard_mouse": true, "timeout_ms": 100 } },
        { "event": { "Key": { "code": 30, "pressed": true } } },
        { "wait_ms": 5 },
        { "mouse_moves": { "count": 50, "hz": 1000, "dx": 1, "dy": 0, "numbered": true } },
        { "events": { "hz": 500, "list": [ { "GamepadButton": { "slot": 2, "button": "A", "pressed": true } }, "ReleaseAll" ] } },
        "release_all"
    ]
}"#;

#[test]
fn the_documented_example_parses_and_plays() {
    let script = InputScript::from_json(EXAMPLE).expect("script");
    assert_eq!(script.steps.len(), 6);
    let target = Collect {
        events: RefCell::new(Vec::new()),
        allowed: Allowed {
            keyboard_mouse: true,
            gamepad_slot: None,
        },
    };
    let report = script.play(&target).expect("play");
    assert_eq!(report.events, 1 + 50 + 2 + 1);
    let events = target.events.borrow();
    let moves: Vec<i32> = events
        .iter()
        .filter_map(|(_, event)| match event {
            InputEvent::MouseMove { dx, .. } => Some(*dx),
            _ => None,
        })
        .collect();
    assert_eq!(moves, (1..=50).collect::<Vec<_>>());
    assert!(
        report.elapsed >= Duration::from_millis(5 + 49 + 2),
        "{:?}",
        report.elapsed
    );
    let first = events[1].0;
    let last = events[50].0;
    let span = last - first;
    coroom_testkit::timing_assert!(
        span >= Duration::from_millis(48) && span < Duration::from_millis(80),
        "50 moves at 1000 Hz in {span:?}"
    );
    assert_eq!(events.last().map(|(_, e)| *e), Some(InputEvent::ReleaseAll));
}

#[test]
fn waiting_for_permissions_times_out_with_an_explanation() {
    let script = InputScript::from_json(EXAMPLE).expect("script");
    let target = Collect {
        events: RefCell::new(Vec::new()),
        allowed: Allowed::default(),
    };
    let err = script.play(&target).expect_err("no permissions");
    assert!(err.to_string().contains("view only"), "{err}");
    assert!(target.events.borrow().is_empty());
}

#[test]
fn text_without_a_key_is_an_event_too() {
    let script =
        InputScript::from_json(r#"{"steps": [{"event": {"Text": {"ch": "\u00f1"}}}, {"events": {"hz": 1000, "list": [{"Text": {"ch": "😀"}}]}}]}"#)
            .expect("script");
    let target = Collect {
        events: RefCell::new(Vec::new()),
        allowed: Allowed::default(),
    };
    script.play(&target).expect("play");
    let events: Vec<InputEvent> = target.events.borrow().iter().map(|(_, e)| *e).collect();
    assert_eq!(
        events,
        vec![
            InputEvent::Text { ch: '\u{f1}' },
            InputEvent::Text { ch: '😀' }
        ]
    );
}

#[test]
fn bad_scripts_are_rejected() {
    assert!(InputScript::from_json("{}").is_err());
    assert!(InputScript::from_json(r#"{"steps": [{"saltar": 3}]}"#).is_err());
    let script =
        InputScript::from_json(r#"{"steps": [{"events": {"hz": 0, "list": ["ReleaseAll"]}}]}"#)
            .expect("it is read");
    let target = Collect {
        events: RefCell::new(Vec::new()),
        allowed: Allowed::default(),
    };
    assert!(script.play(&target).is_err(), "0 Hz is not valid");
}
