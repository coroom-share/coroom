use coroom_desktop::remote::play_script;
use coroom_session::input::script::Step;
use coroom_session::input::{GamepadAxis, GamepadButton, InputEvent, RecordingSink};
use coroom_session::{Permissions, Session, SessionError};
use coroom_testkit::timing_assert;

use crate::common::TestServer;
use crate::support::*;

fn pad_events(pressed: bool, value: i16) -> Vec<InputEvent> {
    vec![
        InputEvent::GamepadButton {
            slot: 2,
            button: GamepadButton::A,
            pressed,
        },
        InputEvent::GamepadAxis {
            slot: 2,
            axis: GamepadAxis::LeftX,
            value,
        },
        InputEvent::GamepadAxis {
            slot: 2,
            axis: GamepadAxis::RightTrigger,
            value: value.abs(),
        },
    ]
}

fn buttons(events: &[InputEvent]) -> Vec<InputEvent> {
    events
        .iter()
        .copied()
        .filter(|e| matches!(e, InputEvent::GamepadButton { .. }))
        .collect()
}

fn last_axis(events: &[InputEvent]) -> Option<InputEvent> {
    events.iter().rev().copied().find(|e| {
        matches!(
            e,
            InputEvent::GamepadAxis {
                axis: GamepadAxis::LeftX,
                ..
            }
        )
    })
}

#[test]
fn c_gamepad_slot_2_is_only_for_its_guest() {
    let _serial = serial();
    let server = TestServer::start();
    let sink = RecordingSink::new();
    let mut host = host(&server, &sink);
    let code = room_code(&host);
    let mut first = guest(&server, &code);
    let first_id = connected(&host, &first, 0);
    let mut second = guest(&server, &code);
    let second_id = connected(&host, &second, 1);

    let pad = Permissions {
        gamepad_slot: Some(2),
        ..Permissions::VIEW_ONLY
    };
    allow(&mut host, &first, first_id, pad);
    wait_until("the gamepad of slot 2", LIMIT, || {
        sink.assigned_slots() == vec![2]
    });
    assert!(matches!(
        host.set_permissions(second_id, pad),
        Err(SessionError::InvalidPermissions(_))
    ));
    assert!(matches!(
        host.set_permissions(
            second_id,
            Permissions {
                gamepad_slot: Some(9),
                ..Permissions::VIEW_ONLY
            }
        ),
        Err(SessionError::InvalidPermissions(_))
    ));

    let mut expected = Vec::new();
    for i in 0..20i16 {
        let events = pad_events(i % 2 == 0, i * 1000 - 9000);
        expected.extend(events.iter().copied());
        play_script(
            &first.input(),
            &script(vec![
                Step::Events {
                    list: events,
                    hz: 250.0,
                },
                Step::WaitMs(4),
            ]),
        )
        .expect("script of the first");
    }
    play_script(
        &second.input(),
        &script(vec![Step::Events {
            list: pad_events(true, 32_000),
            hz: 250.0,
        }]),
    )
    .expect("script of the second");

    let final_axis = InputEvent::GamepadAxis {
        slot: 2,
        axis: GamepadAxis::LeftX,
        value: 19 * 1000 - 9000,
    };
    wait_until("the gamepad events", LIMIT, || {
        let got = sink.events_of(first_id);
        buttons(&got).len() >= 20 && last_axis(&got) == Some(final_axis)
    });
    wait_until("the drops of the second", LIMIT, || {
        status(&host, second_id).input.dropped >= 3
    });
    let got = sink.events_of(first_id);
    assert!(
        got.iter().all(|event| matches!(
            event,
            InputEvent::GamepadButton { slot: 2, .. } | InputEvent::GamepadAxis { slot: 2, .. }
        )),
        "{got:?}"
    );
    assert_eq!(buttons(&got), buttons(&expected), "buttons in order");
    assert_eq!(last_axis(&got), Some(final_axis), "the last axis value");
    timing_assert!(
        got.len() == expected.len(),
        "{} gamepad events of {}: the sender merged axes",
        got.len(),
        expected.len()
    );
    assert!(sink.events_of(second_id).is_empty(), "{:?}", sink.log());
    assert_eq!(status(&host, second_id).input.applied, 0);
    print_latency("(c) first", &status(&host, first_id).input);
    second.close();
    first.close();
    host.close();
    drop(server);
}
